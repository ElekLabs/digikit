//! Give a kit the values of an effect that arrives, keep them for one that comes back, and clear a row when its effect leaves.
use super::{hook_runs, mark, Knobs};
use crate::effects::name_hash;
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::{iw, rd32};

impl Knobs {
    /// The effect record `b` of module `owner` is placed in row `k`: its knob count, and the effect ID and the defaults handed to the kit hooks (the defaults first, then the ID, so a
    /// kit load between the two stores cannot restore values against defaults that are not there yet). The effect that left this row comes back (a reload or a live load after an
    /// unload) with the live kit the one it left and no kit loaded or initialised since: the row's values in the array are the user's, so they stay and the next tick sends them.
    /// Otherwise a kit object that is live already holds nothing of this effect (the init hook ran before the effect was here): its defaults go in now.
    ///
    /// # Safety
    /// `b` is a validated EFFECT record and `lease` has written its rows.
    pub unsafe fn seed<C: CoreApi>(&mut self, core: &C, owner: u8, k: usize, b: *const u8) {
        let inf = info(core);
        self.nknob[k] = rd32(b.add(8)) as u8;
        let id = rd32(b.add(12));
        self.publish_row(core, inf, k, id);
        let live = kit(core, inf);
        let back = live != 0
            && id != 0
            && self.parked_id[k] == id
            && self.parked_mod[k] == name_hash(core.module_name(owner))
            && self.parked_kit[k] == live
            && self.parked_hooks[k] == hook_runs()
            && core.rd16(live + iw(inf, w::ARRAY_OFF) + 2 * iw(inf, w::MARK_INDEX))
                == iw(inf, w::MARK_VALUE) as i32;
        self.parked_id[k] = 0;
        self.parked_mod[k] = 0;
        if live != 0 && !back {
            self.seed_row(core, inf, k, live + iw(inf, w::ARRAY_OFF));
            mark(core, inf, live + iw(inf, w::ARRAY_OFF));
            self.seeds += 1;
        }
        self.publish_counts();
    }

    /// The effect of row `k` (the module whose name hashes to `module_hash`) is about to leave: what a load of the same effect needs to find the user's values again.
    pub unsafe fn park<C: CoreApi>(&mut self, core: &C, k: usize, module_hash: u32) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        self.parked_id[k] = self.id[k];
        self.parked_mod[k] = module_hash;
        self.parked_kit[k] = kit(core, inf);
        self.parked_hooks[k] = hook_runs();
    }

    /// The effect of row `k` has left: no glyph points into its module any more, the kit hooks get no ID and no default for the row, and no value is in force; its parameter rows stay: the loader frees them when the module vacates (`PlatformTable::vacate_consumer`). Also the undo of a load that was refused after its lease (`give_back`). Safe to repeat.
    pub unsafe fn release<C: CoreApi>(&mut self, core: &C, k: usize) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        // no glyph may point into the image of the module that left
        self.glyphs
            .forget(iw(inf, w::P_FIRST) + (k * WORDS) as u32, WORDS);
        // the defaults go to 0 before the row's table is published: the kit hooks must not keep the defaults of the effect that left
        let mut j = 0;
        while j < WORDS {
            self.def[k][j] = 0;
            j += 1;
        }
        self.publish_row(core, inf, k, 0);
        j = 0;
        while j < WORDS {
            self.cur[k][j] = 0;
            self.def[k][j] = 0;
            self.dsp[k][j] = -1;
            self.want[k][j] = -1;
            j += 1;
        }
        self.nknob[k] = 0;
        self.publish_counts();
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
    unsafe fn publish_row<C: CoreApi>(&mut self, core: &C, inf: *const u32, k: usize, id: u32) {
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

    /// The defaults of effect row `k` into the kit array `arr`.
    pub(super) unsafe fn seed_row<C: CoreApi>(
        &mut self,
        core: &C,
        inf: *const u32,
        k: usize,
        arr: u32,
    ) {
        let mut j = 0;
        while j < WORDS {
            if self.has_word(k, j) {
                core.wr16(arr + 2 * value_index(inf, k, j), self.def[k][j]);
                self.cur[k][j] = self.def[k][j];
            }
            j += 1;
        }
    }

    /// The effect ID of row `k` the kit hooks have (0: none).
    pub fn id(&self, k: usize) -> u32 {
        self.id.get(k).copied().unwrap_or(0)
    }
}
