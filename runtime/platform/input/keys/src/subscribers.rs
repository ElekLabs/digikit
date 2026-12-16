//! The key subscribers.

use crate::subscriber_slot::SubscriberSlot;
use core::cell::Cell;
use core::ffi::c_void;

/// The slots of the table: the subscribers that can be set at once. It is the capacity of the platform table `key_subscribers` (`[limits] key_subscribers` of every device file, which
/// `tools/nx/key-slots.mjs` checks against this number): the descriptor of that table names the image's `key_slots` as its one column.
pub const SLOTS: usize = 16;

/// A subscriber: `vc` is the walker's view controller and `event` the firmware's `KeyEvent` (+0xc the key code, +0x10 the flags, bit 0 set on a press). Every subscriber is offered
/// every event. A nonzero answer on a new down is a claim: the up and the repeats of that key then go to the subscriber alone and no view sees them. The answer for any other event is ignored.
pub type Subscriber = unsafe extern "C" fn(vc: *mut c_void, event: *const c_void) -> u32;

/// Why a subscribe was refused; nothing changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SubscribeError {
    /// Every slot holds a subscriber.
    Full,
    /// The routine is subscribed already.
    Duplicate,
}

/// The slots, one subscriber each, empty when free. The memory is the column `key_slots` of the platform table `key_subscribers`: one routine pointer per row, null when free.
///
/// Context: `subscribe` and `unsubscribe` run in the UI task only (a service file subscribes in its start and unsubscribes in its stop, both in the UI task), and so does the walk. A walk
/// is never inside a subscriber when a subscribe or unsubscribe runs, and a subscriber that unsubscribes itself during the walk only empties its own slot.
#[repr(transparent)]
pub struct KeySubscribers {
    slots: [Cell<Option<Subscriber>>; SLOTS],
}

impl KeySubscribers {
    pub const fn new() -> Self {
        Self {
            slots: [const { Cell::new(None) }; SLOTS],
        }
    }

    /// Puts `subscriber` in the first free slot.
    pub fn subscribe(&self, subscriber: Subscriber) -> Result<SubscriberSlot, SubscribeError> {
        let mut free = None;
        for (index, cell) in self.slots.iter().enumerate() {
            match cell.get() {
                Some(held) if core::ptr::fn_addr_eq(held, subscriber) => {
                    return Err(SubscribeError::Duplicate)
                }
                None if free.is_none() => free = Some((index, cell)),
                _ => {}
            }
        }
        let (index, cell) = free.ok_or(SubscribeError::Full)?;
        cell.set(Some(subscriber));
        SubscriberSlot::new(index).ok_or(SubscribeError::Full)
    }

    /// Frees the slot of `subscriber`. Returns whether it held one.
    pub fn unsubscribe(&self, subscriber: Subscriber) -> bool {
        self.slots
            .iter()
            .find(|cell| {
                cell.get()
                    .is_some_and(|held| core::ptr::fn_addr_eq(held, subscriber))
            })
            .map(|cell| cell.set(None))
            .is_some()
    }

    /// The subscriber in `slot` now, `None` when the slot is free.
    pub fn at(&self, slot: SubscriberSlot) -> Option<Subscriber> {
        self.slots.get(slot.index()).and_then(Cell::get)
    }
}

impl Default for KeySubscribers {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
