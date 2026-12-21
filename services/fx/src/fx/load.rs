//! The one load and the one unload of an effect. `Fx` holds the parts and this file orders them; a part knows nothing of another.
//!
//! A load takes in order: the knob rows (`Knobs::lease`), then the send cell (`Sends::lease`); a refusal of either gives back what was taken through `forget_row`, the verbs an unload
//! uses, and nothing of the effect is published. Past the last refusal it publishes: the DSP row, the effect's row, the kit hooks' values, the page and list, the route view, the glyphs.
//! An unload (also of a module whose effect is refused, or that is replaced: `detach`) parks the user's values, takes the effects out of the rows and the list, and runs `forget_row` for
//! each row. Each verb is safe to repeat, so doing either twice changes nothing.
//!
//! The order of `forget_row` is the one of the code before the parts were split: the page row, the glyphs and the kit hooks' defaults, the knob state, the send cell and
//! amounts, then the link's live values of the row. Everything the DSP, the stock memory or a hook reads goes before the state that only this service reads.
use super::Fx;
use crate::effects::{Effect, ModuleId, ModuleOwner, RowSet};
use crate::image;
use crate::route::routes_of;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::{E_FORMAT, E_NO_REGISTRY, E_PAGE_FULL, OK};

impl Fx {
    /// Load the effect of the EFFECT record `b` of module `module` into the row the DSP part claimed for it: decide (reads only), take (the knob rows, then the send cell; a refusal gives
    /// back what was taken, newest first, through `forget_row`), publish (nothing can fail). `glyphs` are the `dk_glyph`s the effect gave its knobs (`dk_fx_param_set_glyph`; 0: stock).
    /// The status of the first refusal, or `OK`.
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
        let mut effect = Effect::new(
            module,
            ModuleId::of_name(core.module_name(owner)),
            routes_of(self.dsp.flags(k)),
        );
        let sent = self.sends.lease(core, k, &mut effect, b.add(16));
        if sent != OK {
            self.forget_row(core, k);
            self.knobs.give_back(core, owner, k);
            return sent;
        }
        // from here nothing can fail
        self.dsp
            .set_route(k, effect.route().wire().into(), self.sends.amounts(k));
        let placed = self.effects.place(k, effect);
        debug_assert!(placed, "the row is claimed by the module and not loaded");
        self.knobs.seed(core, owner, k, b);
        self.dsp.set_mix(k, self.knobs.mix_word(k));
        self.pages.publish(core, &self.effects, k, b, codes);
        self.route_view.publish(core, &self.effects);
        self.knobs
            .register_glyphs(core, k, glyphs, rd32(b.add(8)) as usize);
        OK
    }

    /// The effects of module `module` leave their rows (which it still holds): what a load of the same effect needs to find the user's values is parked, the effects go out of their rows
    /// and the list, then `forget_row` gives back each row. Safe to repeat.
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
        self.pages.unlist(core, &self.effects);
        for k in gone.iter() {
            self.forget_row(core, k);
        }
        self.route_view.publish(core, &self.effects);
    }

    /// Everything a load took or published for effect row `k`, given back, in the order of the module comment, except the knob rows: a refused load gives those back itself (`Knobs::give_back`), and an unload leaves them to the loader, which frees a vacating module's rows (`PlatformTable::vacate_consumer`). The one undo of a load and of an unload.
    unsafe fn forget_row<C: CoreApi>(&mut self, core: &C, k: usize) {
        self.pages.retract(core, k);
        self.knobs.release(core, k);
        self.sends.release(core, k);
        self.dsp.forget(core, k);
    }
}
