//! The kit's values of the knobs: the raw value of a float and the float of a raw value.
use crate::image::*;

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
