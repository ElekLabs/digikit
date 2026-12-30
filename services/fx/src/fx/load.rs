//! The one load and the one unload of an effect. `Fx` holds the parts and this file orders them; a part knows nothing of another.
//!
//! A load takes in order: the knob rows (`Knobs::lease`), then the send cell (`Sends::lease`); a refusal of the send cell gives the knob rows back (`Knobs::give_back`) and nothing else,
//! since nothing of the effect was published and the cell leaves its own state as it was. Past the last refusal it publishes: the DSP row, the effect's row, the kit hooks' values, the page row, the views' page lists, the route view, the glyphs.
//! An unload (also of a module whose effect is refused, or that is replaced: `detach`) takes the effects out of the rows and the views, and runs `forget_row` for
//! each row. Each verb is safe to repeat, so doing either twice changes nothing.
//!
//! The order of `forget_row` is the one of the code before the parts were split: the page row, the glyphs and the kit hooks' defaults, the knob state, the link's live values of the
//! row, then the send cell and amounts.
use super::Fx;
use crate::click::Action;
use crate::effects::{Effect, ModuleId, ModuleOwner, RowSet};
use crate::image;
use crate::route::routes_of;
use crate::route::Route;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::{E_FORMAT, E_NO_REGISTRY, E_PAGE_FULL, OK};

impl Fx {
    /// Load the effect of the EFFECT record `b` of module `module` into the row the DSP part claimed for it: decide (reads only), take (the knob rows, then the send cell; a refusal of the
    /// send cell gives the knob rows back), publish (nothing can fail). `glyphs` are the `dk_glyph`s the effect gave its knobs (`glyph` of a parameter entry; 0: stock), `clicks` the
    /// callbacks a click on its knob runs (`on_click` and `arg` of its parameter entries; none: callback 0). The status of the first refusal, or `OK`.
    ///
    /// # Safety
    /// `b` is a validated EFFECT record; the UI task runs it.
    pub(crate) unsafe fn load_effect<C: CoreApi>(
        &mut self,
        core: &C,
        module: ModuleOwner,
        b: *const u8,
        glyphs: &[u32],
        clicks: &[Action; crate::declared::FX_KNOBS],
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
        let mut effect = Effect::new(
            module,
            ModuleId::of_name(core.module_name(owner)),
            routes_of(self.dsp.flags(k)),
        );
        let sent = self.sends.lease(core, k, &mut effect, b.add(16));
        if sent != OK {
            self.knobs.give_back(core, owner, k);
            return sent;
        }
        // from here nothing can fail
        if effect.route() == Route::Send {
            let id = rd32(b.add(12));
            let (notices, reached) = self.sends.arrive(core, self.project, k, &effect, id);
            self.show(notices);
            if !reached {
                self.part.owe_install();
            }
        }
        self.dsp
            .set_route(k, effect.route().wire().into(), self.sends.amounts(k));
        let placed = self.effects.place(k, effect);
        debug_assert!(placed, "the row is claimed by the module and not loaded");
        let (notices, reached) = self.knobs.seed(core, self.project, owner, k, b);
        self.show(notices);
        if !reached {
            self.part.owe_install();
        }
        self.dsp.set_mix(k, self.knobs.mix_word(k));
        self.pages.publish(core, &self.effects, k, b, codes);
        self.place_pages(core);
        self.route_view.publish(core, &self.effects);
        self.knobs
            .register_glyphs(core, k, glyphs, rd32(b.add(8)) as usize);
        // the callbacks a click on the effect's knobs runs, on the row its page took
        self.clicks.set_row(k, owner, clicks);
        OK
    }

    /// The effects of module `module` leave their rows (which it still holds): the effects go out of their rows
    /// and the views, then `forget_row` gives back each row. Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it.
    pub(crate) unsafe fn unload_module<C: CoreApi>(&mut self, core: &C, module: ModuleOwner) {
        if image::info(core).is_null() {
            return;
        }
        let mut gone = RowSet::default();
        for k in self.effects.of_module(module).iter() {
            if self.effects.effect(k).is_some() {
                self.effects.unload(k);
                gone.insert(k);
            }
        }
        if gone.is_empty() {
            return;
        }
        // the views first: a page row is retracted when no view lists it
        self.pages.publish_owners(&self.effects);
        self.place_pages(core);
        for k in gone.iter() {
            self.forget_row(core, k);
        }
        self.route_view.publish(core, &self.effects);
    }

    /// Everything a load took or published for effect row `k`, given back, in the order of the module comment, except the knob rows: a refused load gives those back itself (`Knobs::give_back`), and an unload leaves them to the loader, which frees a vacating module's rows (`PlatformTable::vacate_consumer`). The one undo of a load and of an unload.
    unsafe fn forget_row<C: CoreApi>(&mut self, core: &C, k: usize) {
        self.pages.retract(core, k);
        self.knobs.release(core, k);
        self.dsp.forget(core, k);
        self.sends.release(core, k);
    }
}
