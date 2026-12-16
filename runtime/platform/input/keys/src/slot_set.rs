//! A set of subscriber slots.

use crate::subscriber_slot::SubscriberSlot;

/// Which subscriber slots hold a subscriber: one bit per slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SlotSet(u32);

impl SlotSet {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn with(self, slot: SubscriberSlot) -> Self {
        Self(self.0 | 1 << slot.index())
    }

    pub const fn contains(self, slot: SubscriberSlot) -> bool {
        self.0 >> slot.index() & 1 != 0
    }
}
