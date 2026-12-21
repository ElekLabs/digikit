//! The words an effect row publishes to the DSP, step by step.
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::*;
use dkrt_abi::service::RowWrite;

/// mix, enabled, the 4 amount words, the route, the pc).
pub(crate) unsafe fn row_step<C: CoreApi>(
    core: &C,
    rec: usize,
    want: &mut u32,
    write: bool,
) -> Option<RowWrite> {
    let d = frows();
    let mut frow = MAX_FX;
    let mut k = 0;
    while k < MAX_FX {
        if d.fx_owner[k] == rec as u8 + 1 {
            if *want < FX_STEPS {
                frow = k;
                break;
            }
            *want -= FX_STEPS;
        }
        k += 1;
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
        (at + FXW_P0 + want, d.fx_par[frow][want as usize])
    } else if want == 8 {
        (at + FXW_DESC, d.fx_desc[frow])
    } else if want == 9 {
        (at + FXW_STATE, d.fx_state[frow])
    } else if want == 10 {
        (at + FXW_MIX, d.fx_mix[frow])
    } else if want == 11 {
        (at + FXW_ENABLED, 1)
    } else if want < FX_STEPS - 2 {
        (
            at + FXW_AMT0 + (want - FX_STEP_ROUTE),
            d.fx_amt[frow][(want - FX_STEP_ROUTE) as usize],
        )
    } else if want == FX_STEPS - 2 {
        (at + FXW_ROUTE, d.fx_route[frow])
    } else {
        (at + FXW_PC, d.fx_pc[frow])
    };
    // from the amounts on, the amounts, the route or the pc word may be in the DSP: clear them on failure
    let published = if want >= FX_STEP_ROUTE {
        Some(&mut d.fx_pub[frow])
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
