//! The kit hooks' view of a row (its effect ID and defaults), and clearing a row when its effect leaves.
use super::Knobs;
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;

impl Knobs {
    /// The effect of row `k` has left: its values stay in the row's words of the kits (they follow a clear or a copy of a kit, and the effect that returns finds them), no glyph
    /// points into its module any more, and no value is in force; its parameter rows stay: the loader frees them when the module vacates (`PlatformTable::vacate_consumer`). The
    /// kit hooks keep the row's ID and defaults: a kit the firmware makes while the effect is away gets the effect's defaults, not what stock's init leaves. They go when an
    /// install forgets the row or another effect is placed in it. Also the undo of a load that was refused after its lease (`give_back`). Safe to repeat.
    pub unsafe fn release<C: CoreApi>(&mut self, core: &C, k: usize) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        // no glyph may point into the image of the module that left
        super::knob_glyphs::forget(iw(inf, w::P_FIRST) + (k * WORDS) as u32, WORDS);
        let mut j = 0;
        while j < WORDS {
            self.cur[k][j] = 0;
            self.def[k][j] = 0;
            self.dsp[k][j] = -1;
            self.want[k][j] = -1;
            j += 1;
        }
        self.nknob[k] = 0;
        self.leave_row(k);
        self.publish_counts();
    }

    /// The rows that hold no effect's values any more give the kit hooks no ID and no default (an install forgot them).
    ///
    /// # Safety
    /// The UI task runs it.
    pub(super) unsafe fn unpublish_forgotten<C: CoreApi>(&mut self, core: &C, inf: *const u32) {
        for k in 0..MAX_FX {
            if self.values.key(k).is_none() && self.id[k] != 0 {
                self.publish_row(core, inf, k, 0);
            }
        }
    }

    /// A load refused after its lease gives back the parameter rows `owner` leased for effect row `k`; an unload does not (the loader frees them at vacate). Safe to repeat.
    ///
    /// # Safety
    /// The UI task runs it.
    pub unsafe fn give_back<C: CoreApi>(&mut self, core: &C, owner: u8, k: usize) {
        let inf = info(core);
        if !inf.is_null() {
            self.give_back_rows(core, owner, iw(inf, w::P_FIRST) + (k * WORDS) as u32, WORDS);
        }
    }

    /// Hand the kit hooks the effect ID of row `k` (0: none) and its defaults. An effect's defaults go first and its ID after them, so a kit load between the two stores cannot restore
    /// values against defaults that are not there yet; a row's ID goes to 0 first for the same reason.
    pub(super) unsafe fn publish_row<C: CoreApi>(
        &mut self,
        core: &C,
        inf: *const u32,
        k: usize,
        id: u32,
    ) {
        let (ids, defs) = (iw(inf, w::IDS), iw(inf, w::DEFS));
        if id == 0 {
            core.wr_half(ids + 2 * k as u32, 0);
        }
        let mut j = 0;
        while j < WORDS {
            core.wr_half(defs + 2 * (k * WORDS + j) as u32, self.def[k][j] as u32);
            j += 1;
        }
        if id != 0 {
            core.wr_half(ids + 2 * k as u32, id);
        }
        self.id[k] = id;
    }

    /// The effect ID of row `k` the kit hooks have (0: none).
    pub fn id(&self, k: usize) -> u32 {
        self.id.get(k).copied().unwrap_or(0)
    }
}
