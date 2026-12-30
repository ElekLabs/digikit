//! The slot of a key subscriber.

use crate::subscribers::SLOTS;

/// A slot of the subscriber table, below [`SLOTS`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SubscriberSlot(u8);

impl SubscriberSlot {
    pub const fn new(index: usize) -> Option<Self> {
        if index < SLOTS {
            Some(Self(index as u8))
        } else {
            None
        }
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}
