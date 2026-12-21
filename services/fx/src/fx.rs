//! The owner object of the `fx` service. It owns the parts: the rows of the effect chain (`Effects`: who holds each row, its route and the routes it may take; `DspRows`: the words
//! published to the DSP), the knobs (`Knobs`), the send cells (`Sends`), the page rows and list (`Pages`) and the route change in progress (`RouteChange`), with the collection of one
//! module's builder calls (`Builder`) and what the effect guard has logged (`FxGuard`). A part imports neither another part nor `Fx`: `Fx` is the one that knows the order of a load, an
//! unload and a tick. What something outside the service reads by symbol (the page table, the hooks' tables, `DKRT_FX_COUNTS`) is a static in `image/`, written by the part that owns it
//! (see README.md).
//! `Provider` (`start`, `detach`), `Ticker`, `Reentry` and `Describe` are here, in one block each; `fx/provider.rs` holds the parts.
use crate::declared::Builder;
use crate::dsp_guard::FxGuard;
use crate::dsp_rows::DspRows;
use crate::effects::Effects;
use crate::effects::{Effect, ModuleId, ModuleOwner, Routes, RowSet};
use crate::image;
use crate::image::RowTables;
use crate::knobs::Knobs;
use crate::pages::Pages;
use crate::route::{routes_of, Route};
use crate::route_change::RouteChange;
use crate::route_view;
use crate::sends::Sends;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::{E_FORMAT, E_NO_REGISTRY, E_PAGE_FULL, OK};

/// The fx service: no row held, nothing collected, nothing logged. The file's cell holds the one instance (`Provider::start_in`).
pub struct Fx {
    effects: Effects,
    dsp: DspRows,
    sends: Sends,
    knobs: Knobs,
    pages: Pages,
    builder: Builder,
    guard: FxGuard,
    route_change: RouteChange,
    /// The UI handle the FX ROUTING row was added with (0: the image has no UI, or the row was refused).
    ui: usize,
}

impl Fx {
    /// Make the owner in `slot`, in place: all-zero bytes are the state of `effects`, `dsp` and `guard` (no row held, no word published, nothing logged), and the fields that start
    /// otherwise are written after them. Nothing of the state goes over the stack.
    pub(crate) fn make_in(slot: &mut MaybeUninit<Fx>, ui: usize, tables: RowTables) {
        let at = slot.as_mut_ptr();
        // SAFETY: `at` is valid for one `Fx`; the written fields are the ones whose start is not all-zero bytes
        unsafe {
            at.write_bytes(0, 1);
            Builder::make_in(addr_of_mut!((*at).builder));
            (*at).sends.bind(tables.sends);
            (*at).knobs.bind(tables.knobs);
            addr_of_mut!((*at).ui).write(ui);
        }
    }

    /// An owner with no row held, nothing collected and nothing logged, and no table bound (`start` binds it). A host test makes one this way; the file's `start_in` makes
    /// it in its cell.
    pub fn new() -> Fx {
        let mut slot = MaybeUninit::<Fx>::uninit();
        Fx::make_in(&mut slot, 0, RowTables::closed());
        // SAFETY: `make_in` wrote every field
        unsafe { slot.assume_init() }
    }

    /// The collection of the module whose `init` is open: the builder calls of the service file reach it here.
    pub fn builder(&mut self) -> &mut Builder {
        &mut self.builder
    }

    /// The route change in progress, and the UI handle the popups are shown with (0: none).
    pub fn route_change(&mut self) -> (&mut RouteChange, usize) {
        (&mut self.route_change, self.ui)
    }

    /// The owner of the effect rows.
    pub fn effects(&self) -> &Effects {
        &self.effects
    }

    /// The UI-loop pass over the values of the knobs and the send amounts: the DSP rows that are free to take a value are asked once, and both owners work from that set.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn tick_values<C: CoreApi>(&mut self, core: &C) {
        let live = self.dsp.live_rows(core);
        self.knobs.tick(core, &self.effects, live);
        self.sends.tick(core, &self.effects, live);
    }

    /// The effect pages.
    pub fn pages(&self) -> &Pages {
        &self.pages
    }

    /// Load the effect of the EFFECT record `b` of module `module` into the row the DSP part claimed for it: decide (reads only), take (the knob rows, then the send cell; a refusal gives
    /// back what was taken, newest first), publish (nothing can fail). `glyphs` are the `dk_glyph`s the effect gave its knobs (`dk_fx_param_set_glyph`; 0: stock). The status of the first
    /// refusal, or `OK`.
    ///
    /// # Safety
    /// `b` is a validated EFFECT record; the UI task runs it.
    pub(crate) unsafe fn load_effect<C: CoreApi>(
        &mut self,
        core: &C,
        module: ModuleOwner,
        b: *const u8,
        glyphs: &[u32],
    ) -> i32 {
        let inf = image::info(core);
        if inf.is_null() {
            return E_NO_REGISTRY;
        }
        let owner = module.byte();
        let Some(k) = self.effects.of_module(module).nth(rd32(b) as usize) else {
            return E_FORMAT; // no such effect in the module's DSP section
        };
        if k >= iw(inf, image::w::PAGES) as usize
            || k >= MAX_FX
            || (iw(inf, image::w::VALUES_N) as usize) < (k + 1) * image::WORDS
            || self.effects.is_loaded(k)
        {
            return E_PAGE_FULL;
        }
        let codes = match self.knobs.lease(core, owner, k, b) {
            Ok(codes) => codes,
            Err(refused) => return refused,
        };
        let (allow, dflt) = routes_of(self.dsp.flags(k));
        let mut effect = Effect::new(
            module,
            ModuleId::of_name(core.module_name(owner)),
            Routes { allow, dflt },
        );
        // the send cell, before anything of the effect is published: a refusal gives the knob rows back and leaves nothing of the effect (the loader undoes the rest of the load)
        let sent = self.sends.lease(core, k, &mut effect, b.add(16));
        if sent != OK {
            self.knobs.give_back(core, owner, k);
            return sent;
        }
        // from here nothing can fail: the route and amounts go to the DSP row, the effect takes its row
        self.dsp.set_route(
            k,
            u32::from(effect.route() == Route::Send),
            self.sends.amounts(k),
        );
        let placed = self.effects.place(k, effect);
        debug_assert!(placed, "the row is claimed by the module and not loaded");
        self.knobs.seed(core, owner, k, b);
        self.dsp.set_mix(k, self.knobs.mix_word(k));
        self.pages.publish(core, &self.effects, k, b, codes);
        route_view::publish(core, &self.effects);
        self.knobs
            .register_glyphs(core, k, glyphs, rd32(b.add(8)) as usize);
        OK
    }

    /// The effects of module `module` leave their rows (which it still holds): what a load of the same effect needs to find the user's values is parked, the pages go out of the list, then
    /// the knobs, the DSP link and the send cell of each row are given back. Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn unload_module<C: CoreApi>(&mut self, core: &C, module: ModuleOwner) {
        if image::info(core).is_null() {
            return;
        }
        let mut gone = RowSet::default();
        for k in self.effects.of_module(module).iter() {
            if let Some(effect) = self.effects.effect(k) {
                let hash = effect.id().hash();
                self.knobs.park(core, k, hash);
                self.effects.unload(k);
                gone.insert(k);
            }
        }
        if gone.is_empty() {
            return;
        }
        self.pages.retract(core, &self.effects, gone);
        for k in gone.iter() {
            self.knobs.release(core, k);
            image::fx_forget(core, k);
            self.sends.release(core, k);
        }
        route_view::publish(core, &self.effects);
    }

    /// The knobs.
    pub fn knobs(&self) -> &Knobs {
        &self.knobs
    }

    /// The send cells.
    pub fn sends(&self) -> &Sends {
        &self.sends
    }

    /// The words published to the DSP.
    pub fn dsp(&self) -> &DspRows {
        &self.dsp
    }
}

impl Default for Fx {
    fn default() -> Fx {
        Fx::new()
    }
}

mod provider;
#[cfg(test)]
mod tests;
