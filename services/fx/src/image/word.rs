//! A knob word of a loaded effect, for the click of its knob (`crate::click`): the parameter codes of the rows and a write of a word's value into the kit's array.

use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;
use dkrt_sdk::OK;

/// The parameter code of word 0 of effect row 0 (`P_FIRST` of the bound table); row `k`'s word `j` is `first + k * WORDS + j`. `None`: no table (no effect pages here).
pub unsafe fn param_first<C: CoreApi>(core: &C) -> Option<u32> {
    let inf = info(core);
    if inf.is_null() {
        None
    } else {
        Some(iw(inf, w::P_FIRST))
    }
}

/// The effect row and word of parameter code `code` (`first` from [`param_first`]), when the code is one of this service's knob rows.
pub fn row_word(first: u32, code: i32) -> Option<(usize, usize)> {
    let d = (code as u32).wrapping_sub(first) as usize;
    if code < 0 || d >= MAX_FX * WORDS {
        return None;
    }
    Some((d / WORDS, d % WORDS))
}

/// Words a row has: its knobs and MIX, the last word.
pub const ROW_WORDS: usize = WORDS;

/// Put `raw` (unit * 256, clamped to 0 .. 0x7f00) into the kit's array as the value of word `j` of effect row `k`: the page shows it, and the next `tick` sends it to the DSP as
/// it does after a knob turn. The row is one of the click's (`crate::click::Clicks::target` holds it, so it is a loaded effect's row). 0; `E_ARG` for a row or a word it does not
/// have; `E_STATE` while the table is not bound or there is no live kit (nothing is written).
pub unsafe fn set_word<C: CoreApi>(core: &C, k: usize, j: usize, raw: i32, e_arg: i32, e_state: i32) -> i32 {
    if k >= MAX_FX || j >= WORDS {
        return e_arg;
    }
    let inf = info(core);
    if inf.is_null() {
        return e_state;
    }
    let kit = kit(core, inf);
    if kit == 0 {
        return e_state;
    }
    let n = raw.clamp(0, RAW_MAX);
    core.wr16(kit + iw(inf, w::ARRAY_OFF) + 2 * value_index(inf, k, j), n);
    OK
}
