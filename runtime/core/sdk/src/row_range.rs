//! The values a row template (`DK_ROW_*`) holds, in knob units: the one rule of the machines service at load and of the packer.

use crate::gen_sdk::rows::{ROW_ENCODER, ROW_SLOT};

/// The (min, max) knob units of row template `row`; `None` for an unknown one.
#[inline(always)]
pub const fn row_range(row: u32) -> Option<(i32, i32)> {
    if row == ROW_ENCODER || row == 1 || row == 2 || row == ROW_SLOT {
        Some((0, 127))
    } else if row == 3 {
        Some((0, 1))
    } else if row == 4 {
        Some((4, 124))
    } else if row == 5 {
        Some((0, 3))
    } else {
        None
    }
}
