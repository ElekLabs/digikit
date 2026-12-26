//! The values a row template (`DK_ROW_*`) holds, in knob units: the one rule of the machines service at load and of the packer.

use crate::gen_sdk::rows::{ROW_ENCODER, ROW_SLOT};

/// The (min, max) knob units of row template `row`; `None` for an unknown one.
pub const fn row_range(row: u32) -> Option<(i32, i32)> {
    match row {
        ROW_ENCODER | 1 | 2 | ROW_SLOT => Some((0, 127)),
        3 => Some((0, 1)),
        4 => Some((4, 124)),
        5 => Some((0, 3)),
        _ => None,
    }
}
