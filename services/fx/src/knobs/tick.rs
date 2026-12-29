//! The UI-loop pass: the values of the kit's array against the DSP rows, and what the DSP has taken.
use super::Knobs;
use crate::dsp_rows::DspRows;
use crate::effects::{Effects, RowSet};
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;

impl Knobs {
    /// Once per UI-loop pass: note which values the DSP has taken, put the values in a new kit's array, and hand the words of a row with a change to the link. `live` holds
    /// the effect rows the DSP runs and is free to take a value; `dsp` has the words of a row without a knob.
    pub unsafe fn tick<C: CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        live: RowSet,
        dsp: &DspRows,
    ) {
        if !effects.iter().any(|(_, row)| row.effect().is_some()) {
            return;
        }
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        self.confirm(core, effects);
        self.values(core, effects, live, dsp, inf);
        self.publish_counts();
    }

    /// The effect pages' values: the kit's array against the DSP rows.
    unsafe fn values<C: CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        live: RowSet,
        dsp: &DspRows,
        inf: *const u32,
    ) {
        let mut k;
        let kit = kit(core, inf);
        if kit == 0 {
            return;
        }
        self.controls.follow(kit);
        let arr = kit + iw(inf, w::ARRAY_OFF);
        self.polls = self.polls.wrapping_add(1);
        k = 0;
        while k < MAX_FX {
            if effects.is_loaded(k) {
                // only when the row is in the DSP and no load is going on; the link sends the newest words of the row when it is free
                let mut send = self.controls.due(k);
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
                        send |= n != self.want[k][j];
                    }
                    j += 1;
                }
                if send && live.contains(k) {
                    self.send_row(core, k, dsp.par(k));
                }
            }
            k += 1;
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
