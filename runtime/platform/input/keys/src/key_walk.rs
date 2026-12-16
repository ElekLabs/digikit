//! KeyWalk: one key event through the subscribers and the capture.

use crate::disposition::Disposition;
use crate::key_capture::KeyCapture;
use crate::key_event::KeyEvent;
use crate::slot_set::SlotSet;
use crate::subscriber_slot::SubscriberSlot;
use crate::subscribers::{KeySubscribers, SLOTS};
use core::ffi::c_void;

/// The decision table of docs/plans/shortcuts.md 8.5 rules 1 to 3: it asks the subscribers for each answer and the capture what to do.
pub struct KeyWalk<'a> {
    capture: &'a KeyCapture,
    subscribers: &'a KeySubscribers,
}

impl<'a> KeyWalk<'a> {
    pub const fn new(capture: &'a KeyCapture, subscribers: &'a KeySubscribers) -> Self {
        Self {
            capture,
            subscribers,
        }
    }

    /// Every subscriber is offered `event` in slot order, whatever the others answered; a nonzero answer on a new down is a claim. The capture then decides.
    ///
    /// # Safety
    /// `vc` and `event` are what the firmware's walker was called with (`event` readable as a `KeyEvent`); the subscribers receive them as they are.
    pub unsafe fn run(&self, vc: *mut c_void, event: *const c_void) -> Disposition {
        let parsed = KeyEvent::read(event);
        self.capture.begin(parsed.code(), parsed.flags());
        let mut live = SlotSet::empty();
        for slot in (0..SLOTS).filter_map(SubscriberSlot::new) {
            // the slot is read again at its turn: a subscriber that unsubscribed itself earlier in the walk is gone
            let Some(subscriber) = self.subscribers.at(slot) else {
                continue;
            };
            live = live.with(slot);
            if subscriber(vc, event) != 0 {
                self.capture.claim_subscriber(slot);
            }
        }
        self.capture.dispatch(parsed.flags(), live)
    }
}

#[cfg(test)]
mod tests;
