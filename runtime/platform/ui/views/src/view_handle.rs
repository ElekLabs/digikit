//! The handle of a module view.

use crate::slot_index::SlotIndex;

const SLOT_MASK: usize = 0xff;
const COUNT_SHIFT: u32 = 8;

/// The word a module holds for its view: the reuse count of the slot above the slot number plus one, so that a handle of a view that is gone does nothing to the next view of the slot, and a handle is never 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ViewHandle(usize);

impl ViewHandle {
    pub(crate) const fn new(count: u16, slot: SlotIndex) -> Self {
        Self(((count as usize) << COUNT_SHIFT) | (slot.number() as usize + 1))
    }

    pub const fn from_raw(raw: usize) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> usize {
        self.0
    }

    /// The reuse count the handle carries.
    pub const fn count(self) -> u16 {
        (self.0 >> COUNT_SHIFT) as u16
    }

    /// The slot the handle names, or `None` for a handle that is zero or out of range.
    pub(crate) const fn slot(self) -> Option<SlotIndex> {
        let field = (self.0 & SLOT_MASK) as u32;
        if field == 0 {
            None
        } else {
            SlotIndex::from_number(field - 1)
        }
    }
}
