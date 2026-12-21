//! The kit's values of the knobs: the raw value of a float, the float of a raw value, the mark and the defaults in the kit's array.
use super::*;
use crate::image::*;
use core::ptr::{addr_of_mut, read_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;

/// Kit loads and kit initialisations the hooks of the effect pages have done (their counters move when a kit's rows are replaced).
#[inline]
pub(crate) fn hook_runs() -> u32 {
    unsafe {
        read_volatile(addr_of_mut!(DKRT_FXP_NLOAD))
            .wrapping_add(read_volatile(addr_of_mut!(DKRT_FXP_NINIT)))
    }
}

/// Put the mark of the effect pages into the kit array `arr`: its effect rows hold values.
#[inline]
pub(crate) unsafe fn mark<C: CoreApi>(core: &C, inf: *const u32, arr: u32) {
    core.wr16(
        arr + 2 * iw(inf, w::MARK_INDEX),
        iw(inf, w::MARK_VALUE) as i32,
    );
}

/// The defaults of effect row `k` into the kit array `arr`.
pub(crate) unsafe fn seed_row<C: CoreApi>(core: &C, inf: *const u32, k: usize, arr: u32) {
    let s = fs();
    let mut j = 0;
    while j < WORDS {
        if has_word(s, k, j) {
            core.wr16(arr + 2 * value_index(inf, k, j), s.def[k][j]);
            s.cur[k][j] = s.def[k][j];
        }
        j += 1;
    }
}

pub(crate) use dkrt_svc_rows::copy_text;

/// The raw value of a float default: the nearest of 0 .. 0x7f00 over [min, max].
pub(crate) fn raw_of(def: f32, lo: f32, hi: f32) -> i32 {
    let f = (def - lo) / (hi - lo) * RAW_F + 0.5;
    let n = f as i32;
    if n < 0 {
        0
    } else if n > RAW_MAX {
        RAW_MAX
    } else {
        n
    }
}

/// The float a raw value stands for: min + span * (raw / 0x7f00); the maximum is exact.
#[inline]
pub(crate) fn knob_value(min: u32, span: u32, raw: i32) -> u32 {
    (f32::from_bits(min) + f32::from_bits(span) * (raw as f32 / RAW_F)).to_bits()
}

/// MIX as a float: raw / 0x7f00 (0x7f00 is exactly 1.0, 0 exactly 0).
#[inline]
pub(crate) fn mix_value(raw: i32) -> u32 {
    (raw as f32 / RAW_F).to_bits()
}
