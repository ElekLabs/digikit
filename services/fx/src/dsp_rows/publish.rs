//! The words an effect row publishes to the DSP, step by step.
use super::*;
use crate::effects::RowSet;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::*;
use dkrt_abi::service::RowWrite;

impl DspRows {
    /// Step `*want` of the publication of the rows `rows` (a module's, in record order; `FX_STEPS` steps for each row: the words p0 to p7, the desc and the state, the MIX, enabled, the
    /// 4 amount words, the route, the pc). `*want` becomes the step within the row found; `None` past the last row. With `write` false only the row is found.
    ///
    /// # Safety
    /// The owner lives in the service's static cell, so the `published` byte of a row stays valid until the sequence ends (the loader holds it only inside the load).
    pub unsafe fn next_step<C: CoreApi>(
        &mut self,
        core: &C,
        rows: RowSet,
        want: &mut u32,
        write: bool,
    ) -> Option<RowWrite> {
        // each row of the module takes `FX_STEPS` steps; the steps of the rows passed are taken off `want` for the next service
        let mut frow = MAX_FX;
        for k in 0..MAX_FX {
            if rows.contains(k) {
                if *want < FX_STEPS {
                    frow = k;
                    break;
                }
                *want -= FX_STEPS;
            }
        }
        if frow == MAX_FX {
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
        let want = *want;
        let at = FX_ROW_WORDS * (fxiw(core, F_FIRST) + frow as u32);
        let (word, value) = if want < 8 {
            (at + FXW_P0 + want, self.par[frow][want as usize])
        } else if want == 8 {
            (at + FXW_DESC, self.desc[frow])
        } else if want == 9 {
            (at + FXW_STATE, self.state[frow])
        } else if want == 10 {
            (at + FXW_MIX, self.mix[frow])
        } else if want == 11 {
            (at + FXW_ENABLED, 1)
        } else if want < FX_STEPS - 2 {
            (
                at + FXW_AMT0 + (want - FX_STEP_ROUTE),
                self.amt[frow][(want - FX_STEP_ROUTE) as usize],
            )
        } else if want == FX_STEPS - 2 {
            (at + FXW_ROUTE, self.route[frow])
        } else {
            (at + FXW_PC, self.pc[frow])
        };
        // from the amounts on, the amounts, the route or the pc word may be in the DSP: clear them on failure
        let published = if want >= FX_STEP_ROUTE {
            // SAFETY: see above
            Some(&mut *(&mut self.published[frow] as *mut u8))
        } else {
            None
        };
        // the pc word makes the row visible: it ends the row, and a failed sequence frees it again
        let last = want == FX_STEPS - 1;
        Some(RowWrite {
            win: WIN_FX,
            word,
            value,
            published,
            last,
            has_undo: last,
            undo: if last { FX_FREE_PC } else { 0 },
        })
    }
}
