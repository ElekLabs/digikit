//! Claiming and giving back the voice rows of a module, and the row words in publish order.
use super::*;
use crate::type_numbers::TypeNumbers;
use crate::voices::voice_rows::RowWords;
use crate::voices::Voices;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::*;
use dkrt_abi::mem::{iw, rd32};
use dkrt_abi::service::{Claim, RowWrite};
use dkrt_svc_rows::RowTable;

impl Voices {
    /// Claim the voice rows (lowest free ones first): the state blocks follow image and bss (8-aligned), one block of `voices * stride`
    /// per voice record, in record order.
    pub(crate) unsafe fn claim<C: CoreApi>(
        &mut self,
        core: &C,
        types: &RowTable,
        numbers: &TypeNumbers,
        c: &mut Claim,
    ) {
        let (rec, job, base, byte_shift) = (c.rec, c.job, c.base, c.byte_shift);
        let mut state_at = c.state_at;
        let mut claimed = 0u32;
        let mut v = 0;
        let mut row = 0;
        while v < job.nvoice as usize {
            while row < MAX_ROWS
                && (self.rows.owner(row) != 0 || (row as u32) >= iw(dyndsp(core), I_VFREE))
            {
                row += 1;
            }
            let e = job.voices.add(job.vstride as usize * v);
            let t = numbers.resolve(core, rd32(e.add(VOICE_TYPE as usize)));
            // the placeholder row of this type, if a module of the same number was unloaded: its disabled word keeps the type silent until the row is published
            let mut parked = MAX_ROWS;
            let mut p = 0;
            while p < MAX_ROWS {
                if self.rows.is_placeholder(p) && self.rows.type_of(p) == t {
                    parked = p;
                }
                p += 1;
            }
            let fresh = parked == MAX_ROWS;
            let at = if fresh { row } else { parked };
            let pc = L2_SW_BASE + (base + rd32(e.add(VOICE_ENTRY as usize)) - L2_BYTE_BASE) / 2;
            let mut rng = [0u32; 8];
            let mut k = 0;
            while k < 8 {
                rng[k] = match job.vstride {
                    VOICE_V2 => rd32(e.add(VOICE_V2_RANGES as usize + 4 * k)),
                    VOICE_V3 => rd32(e.add(VOICE_V3_RANGES as usize + 4 * k)),
                    _ => 0,
                };
                k += 1;
            }
            let mut words = RowWords {
                ty: t,
                pc,
                rng,
                note_on: 0,
                state_base: 0,
                stride: 0,
                clear: 0,
                latched: 0,
            };
            if job.vstride == VOICE_V3 {
                let note_on = rd32(e.add(VOICE_NOTE_ON as usize));
                let stride = (rd32(e.add(VOICE_STATE_BYTES as usize)) + 7) & !7;
                words.note_on = if note_on == 0 {
                    0
                } else {
                    L2_SW_BASE + (base + note_on - L2_BYTE_BASE) / 2
                };
                // the byte address of a data symbol at image offset `state_at`: nominal L2_BYTE_BASE + state_at, plus the byte shift
                words.state_base = L2_BYTE_BASE + state_at + byte_shift;
                words.stride = stride;
                words.clear = rd32(e.add(VOICE_CLEAR_BYTES as usize));
                words.latched = rd32(e.add(VOICE_LATCH as usize));
                state_at += rd32(e.add(VOICE_VOICES as usize)) * stride;
            }
            // 2: the DSP holds a disabled placeholder of this type (`next_word` marks the row live one step earlier)
            self.rows.claim(at, rec, words, if fresh { 0 } else { 2 });
            claimed |= 1 << at;
            if fresh {
                row += 1;
            }
            v += 1;
        }
        c.state_at = state_at;
        self.rows.set_mod_rows(rec, claimed);
        self.publish(core, types);
    }

    /// Give back the voice rows module record `rec` claimed.
    pub(crate) unsafe fn release<C: CoreApi>(&mut self, core: &C, types: &RowTable, rec: usize) {
        let mut k = 0;
        while k < MAX_ROWS {
            if self.rows.owner(k) == rec as u8 + 1 {
                self.rows.reset(k, 0, FREE_TYPE, 0);
            }
            k += 1;
        }
        self.rows.set_mod_rows(rec, 0);
        self.publish(core, types);
    }

    /// The voice-row word to publish at step `*want` of module `rec`: a row takes `ROW_STEPS` steps (the 8 ranges, the pc, note_on, state
    /// base, stride, clear bytes, the latch mask, the zeroed-tracks mask, the disabled word cleared, the type).
    pub(crate) unsafe fn next_word<C: CoreApi>(
        &mut self,
        core: &C,
        rec: usize,
        want: &mut u32,
        write: bool,
    ) -> Option<RowWrite> {
        let mut row = MAX_ROWS;
        let mut k = 0;
        while k < MAX_ROWS {
            if self.rows.owner(k) == rec as u8 + 1 {
                if *want < ROW_STEPS {
                    row = k;
                    break;
                }
                *want -= ROW_STEPS;
            }
            k += 1;
        }
        if row == MAX_ROWS {
            return None;
        }
        if !write {
            return Some(RowWrite {
                win: 0,
                word: 0,
                value: 0,
                published: None,
                last: false,
                has_undo: false,
                undo: 0,
            });
        }
        let first = iw(dyndsp(core), I_VFIRST);
        let want = *want;
        let at = ROW_WORDS * (first + row as u32);
        let (offset, value) = self.rows.step_word(row, want);
        let word = at + offset;
        // A fresh row goes live at the type word (the last step): from then on the DSP may hold it, so a failure frees it again (`undo`, and its mark says so
        // for `clear_rows`). A row that reuses a placeholder (`claim` set its mark to 2) is live, disabled, with its type word in place: it goes live at the word-10
        // clear, one step before the type write, so that step carries the mark and the undo (the disabled word takes the type again), and the type write, which
        // changes nothing, has neither.
        let reused = self.rows.published(row) == 2;
        let live_step = if reused { ROW_STEPS - 2 } else { ROW_STEPS - 1 };
        let undo_type = self.rows.type_of(row);
        let published = if want == live_step {
            // SAFETY: the rows are in the owner, which stays where the file made it: the loader holds the mark for one load
            Some(&mut *(self.rows.publish_mark(row) as *mut u8))
        } else {
            None
        };
        let last = want == ROW_STEPS - 1;
        let has_undo = want == live_step;
        let undo = if !has_undo {
            0
        } else if reused {
            undo_type
        } else {
            FREE_TYPE
        };
        Some(RowWrite {
            win: WIN_VOICES,
            word,
            value,
            published,
            last,
            has_undo,
            undo,
        })
    }
}

#[cfg(test)]
mod tests;
