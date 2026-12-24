//! The UI-loop pass: the values of the kit's array against the DSP rows, and what the DSP has taken.
use super::{knob_value, mark, mix_value, Knobs};
use crate::effects::{Effects, RowSet};
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;

impl Knobs {
    /// Once per UI-loop pass: note which values the DSP has taken, put the values in a new kit's array, and hand the changed values to the link. `live` holds the effect rows the DSP
    /// runs and is free to take a value.
    pub unsafe fn tick<C: CoreApi>(&mut self, core: &C, effects: &Effects, live: RowSet) {
        if !effects.iter().any(|(_, row)| row.effect().is_some()) {
            return;
        }
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        self.confirm(core, effects);
        self.values(core, effects, live, inf);
        self.publish_counts();
    }

    /// The effect pages' values: the kit's array against the DSP rows.
    unsafe fn values<C: CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        live: RowSet,
        inf: *const u32,
    ) {
        let mut k;
        let kit = kit(core, inf);
        if kit == 0 {
            return;
        }
        let arr = kit + iw(inf, w::ARRAY_OFF);
        if core.rd16(arr + 2 * iw(inf, w::MARK_INDEX)) != iw(inf, w::MARK_VALUE) as i32 {
            // no mark: the hooks of the effect pages have not given this kit object its rows (a kit that was there before the effect was loaded: another pattern's, or one the
            // firmware cleared without them): the defaults, and the mark, before anything is read from it (a zero is never sent)
            k = 0;
            while k < MAX_FX {
                if effects.is_loaded(k) {
                    self.seed_row(core, inf, k, arr);
                }
                k += 1;
            }
            mark(core, inf, arr);
            self.seeds += 1;
            self.kit = kit;
            return;
        }
        if kit != self.kit {
            self.adopts += 1; // a kit object with its rows: the live kit changed (a pattern change); the poll sends what differs from the DSP
            self.kit = kit;
            return;
        }
        self.polls = self.polls.wrapping_add(1);
        k = 0;
        while k < MAX_FX {
            if effects.is_loaded(k) {
                let mut j = 0;
                while j < WORDS {
                    if self.has_word(k, j) {
                        let raw = core.rd16(arr + 2 * value_index(inf, k, j));
                        let n = if raw < 0 {
                            0
                        } else if raw > RAW_MAX {
                            RAW_MAX
                        } else {
                            raw
                        };
                        if n != self.cur[k][j] {
                            self.cur[k][j] = n;
                            self.changes += 1;
                        }
                        // only when the row is in the DSP and no load is going on; the link sends the newest value of the word when it is free
                        if n != self.want[k][j] && live.contains(k) {
                            self.set_knob(core, k, j, n);
                        }
                    }
                    j += 1;
                }
            }
            k += 1;
        }
    }

    /// The link slot and the DSP word of word `j` of effect row `k` for the raw value `n`: knob j is word 4 + j (a float in [min, max]), MIX is word 13.
    unsafe fn knob_word<C: CoreApi>(
        &self,
        c: &C,
        k: usize,
        j: usize,
        n: i32,
    ) -> Option<(dkrt_abi::link::Slot, u32)> {
        let (word, bits) = if j == WORDS - 1 {
            (dkrt_abi::dsp::FXW_MIX, mix_value(n))
        } else {
            (4 + j as u32, knob_value(self.min[k][j], self.span[k][j], n))
        };
        fx_slot(c, k, word).map(|slot| (slot, bits))
    }

    /// Hand the raw value `n` of word `j` of effect row `k` to the link as the word's live value.
    pub(crate) unsafe fn set_knob<C: CoreApi>(
        &mut self,
        c: &C,
        k: usize,
        j: usize,
        n: i32,
    ) -> bool {
        match self.knob_word(c, k, j, n) {
            Some((slot, bits)) => {
                c.link_set(slot, bits);
                self.want[k][j] = n;
                true
            }
            None => false,
        }
    }

    /// Note the values the DSP has taken: a word whose live value the link confirms is the DSP's.
    unsafe fn confirm<C: CoreApi>(&mut self, core: &C, effects: &Effects) {
        let mut k = 0;
        while k < MAX_FX {
            if effects.is_loaded(k) {
                let mut j = 0;
                while j < WORDS {
                    let n = self.want[k][j];
                    if self.has_word(k, j) && n >= 0 && n != self.dsp[k][j] {
                        if let Some((slot, bits)) = self.knob_word(core, k, j, n) {
                            if core.link_confirmed(slot) == Some(bits) {
                                self.dsp[k][j] = n;
                                self.sent += 1;
                            }
                        }
                    }
                    j += 1;
                }
            }
            k += 1;
        }
        self.errors = core.link_errors();
    }
}
