//! Which of a machine's two canvas pages a page takes: the one rule of the machines service at load and of the packer.

use crate::gen_sdk::declaration::{
    PAGE_FLAG_STOCK_OVERLAY as OVERLAY, PAGE_FLAG_WIDE_CANVAS as WIDE,
};

/// The slot, 0 or 1, of the page with `flags`: `only` when it is the machine's one canvas page, `taken` the bits of the slots that its earlier pages hold. A slot that is
/// taken is a clash, which the caller refuses.
pub const fn canvas_page_slot(flags: u32, only: bool, taken: u32) -> u32 {
    if flags & OVERLAY != 0 {
        0
    } else if flags & WIDE != 0 || (only && flags == 0) || taken & 1 != 0 {
        1
    } else {
        0
    }
}
