//! The cookie of a view that took a key, or of a key that no view hears.

use crate::slot_index::SlotIndex;
use dkrt_input_keys::ViewCookie;

const SLOT_MASK: u32 = 0xff;
const COUNT_SHIFT: u32 = 8;

/// The word of a view's key capture and of a deferred close: the slot, and the reuse count of the slot in the bits above. A word that came in from outside is kept whole, so a count
/// that no slot has ever had matches no view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SlotCookie(u32);

impl SlotCookie {
    pub const fn new(slot: SlotIndex, count: u16) -> Self {
        Self(slot.number() | ((count as u32) << COUNT_SHIFT))
    }

    /// The cookie of a key that no view hears: it names no slot, so `route` consumes the key's repeats and release without a call, and no unwind of a view ever matches it.
    pub const fn nobody() -> Self {
        Self(SLOT_MASK)
    }

    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    /// The slot of the cookie, or `None` when it is not below `DK_UI_VIEWS`.
    pub(crate) const fn slot(self) -> Option<SlotIndex> {
        SlotIndex::from_number(self.0 & SLOT_MASK)
    }

    pub(crate) const fn count(self) -> u32 {
        self.0 >> COUNT_SHIFT
    }

    /// The cookie as core/input keeps it (24 bits: a count is 16).
    pub(crate) const fn view_cookie(self) -> ViewCookie {
        ViewCookie::from_raw(self.0)
    }
}
