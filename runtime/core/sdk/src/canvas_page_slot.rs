//! Which of a machine's two canvas pages a page takes: the one rule of the machines service at load and of the packer.

use crate::gen_sdk::declaration::{
    PAGE_FLAG_STOCK_OVERLAY as OVERLAY, PAGE_FLAG_WIDE_CANVAS as WIDE,
};

/// The slot, 0 or 1, of the page with `flags`: `plain` when it is the machine's one canvas page and has no flags, `taken` the bits of the slots that its earlier pages hold.
/// A slot that is taken is a clash, which the caller refuses.
#[allow(clippy::if_same_then_else)] // one branch for each case of the rule
#[inline(always)]
pub const fn canvas_page_slot(flags: u32, plain: bool, taken: u32) -> u32 {
    if flags & OVERLAY != 0 {
        0
    } else if flags & WIDE != 0 {
        1
    } else if plain {
        1
    } else if taken & 1 == 0 {
        0
    } else {
        1
    }
}
