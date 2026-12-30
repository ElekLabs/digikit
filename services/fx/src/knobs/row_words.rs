//! The words of an effect row that the knobs give the DSP, words `FXW_P0` to `FXW_MIX`: p0 to p7, the control word (`RowControls`) and MIX. They go in one transfer
//! (`link_set_run`), so the DSP reads them all from before a change or all from after it.
use super::{knob_value, mix_value, Knobs};
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{FXW_CONTROL, FXW_MIX, FXW_P0};
use dkrt_abi::link::{Slot, RUN_WORDS};

const P_WORDS: usize = (FXW_CONTROL - FXW_P0) as usize;
const _: () = assert!(RUN_WORDS == (FXW_MIX - FXW_P0 + 1) as usize);

impl Knobs {
    /// The word of the DSP row that holds word `j` of the page: knob `j` is word `FXW_P0 + j`, MIX is word `FXW_MIX`.
    fn dsp_word(j: usize) -> u32 {
        if j == WORDS - 1 {
            FXW_MIX
        } else {
            FXW_P0 + j as u32
        }
    }

    /// The bits of the raw value `n` of word `j` of effect row `k`: a float in the knob's [min, max], MIX in [0, 1].
    fn bits(&self, k: usize, j: usize, n: i32) -> u32 {
        if j == WORDS - 1 {
            mix_value(n)
        } else {
            knob_value(self.min[k][j], self.span[k][j], n)
        }
    }

    /// The link slot and the DSP word of word `j` of effect row `k` for the raw value `n`.
    pub(super) unsafe fn knob_word<C: CoreApi>(
        &self,
        c: &C,
        k: usize,
        j: usize,
        n: i32,
    ) -> Option<(Slot, u32)> {
        fx_slot(c, k, Self::dsp_word(j)).map(|slot| (slot, self.bits(k, j, n)))
    }

    /// Hand the words of effect row `k` to the link: the values in force (`cur`), the declared words `par` where no knob has changed, and the row's control word.
    pub(super) unsafe fn send_row<C: CoreApi>(&mut self, c: &C, k: usize, par: [u32; P_WORDS]) {
        let Some(slot) = fx_slot(c, k, FXW_P0) else {
            return;
        };
        let mut words = [0; RUN_WORDS];
        for (j, word) in words.iter_mut().take(P_WORDS).enumerate() {
            if self.is_knob(k, j) && self.cur[k][j] != self.want[k][j] {
                self.turned[k] |= 1 << j;
            }
            *word = if self.turned[k] & 1 << j != 0 {
                self.bits(k, j, self.cur[k][j])
            } else {
                par[j]
            };
        }
        words[P_WORDS] = self.controls.take(k);
        words[(FXW_MIX - FXW_P0) as usize] = self.bits(k, WORDS - 1, self.cur[k][WORDS - 1]);
        c.link_set_run(slot, &words);
        for j in 0..WORDS {
            if self.has_word(k, j) {
                self.want[k][j] = self.cur[k][j];
            }
        }
    }
}
