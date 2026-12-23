//! The answer to "which module page is on top": the C struct `ui_top_page` of `view_pool.h`, read by the shortcuts service through core/ui's info table `ui_scope_info`.

use core::mem::offset_of;
use dkrt_sdk::module_owner::ModuleOwner;

/// The page on top: its owner (the owner key of the module that opened it, a `ModuleOwner`: never a core view's owner), the hash of its `id` (`dkheader::name_hash` of the text; an action's `scope` is the same hash), the chord list its focused
/// component pushed (the address and the count of `dk_chord` entries; empty when none) and whether it is modal. The same layout as the C struct: words of pointer size.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TopPage {
    owner: usize,
    id: u32,
    chords: *const u8,
    count: u32,
    modal: u32,
}

impl TopPage {
    /// The field offsets in the order of the C struct, for the layout test.
    pub const OFFSETS: [usize; 5] = [
        offset_of!(TopPage, owner),
        offset_of!(TopPage, id),
        offset_of!(TopPage, chords),
        offset_of!(TopPage, count),
        offset_of!(TopPage, modal),
    ];

    pub(crate) fn of(
        owner: ModuleOwner,
        id: u32,
        chords: *const u8,
        count: u32,
        modal: bool,
    ) -> Self {
        Self {
            owner: owner.key(),
            id,
            chords,
            count,
            modal: u32::from(modal),
        }
    }
}
