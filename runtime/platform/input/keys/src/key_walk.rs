//! KeyWalk: one key event through the subscribers and the capture.

use crate::disposition::Disposition;
use crate::key_capture::KeyCapture;
use crate::key_event::KeyEvent;
use crate::key_flags::KeyFlags;
use crate::panel_code::PanelCode;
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
        self.walk(vc, event, KeyEvent::read(event))
    }

    /// The release of a key that the firmware's decoder dropped (finding 220) reaches the walk here, from the UI loop and not from the walker: every subscriber is offered the up, the entry of
    /// the key makes the transition of an up (`dispatch`), and the up is consumed whatever the entry was, because the stock walker never gets it. The event has no view controller (`vc` is
    /// null) and its flags are `flags` as a release. A key with no entry costs the subscribers a call and nothing else.
    pub fn deliver_dropped(&self, code: PanelCode, flags: KeyFlags) {
        let event = KeyEvent::new(code, flags.as_release());
        let image = event.image();
        // SAFETY: `image` has the layout of the words of a `KeyEvent` that `walk` and the subscribers read.
        unsafe { self.walk(core::ptr::null_mut(), (&raw const image).cast(), event) };
    }

    unsafe fn walk(&self, vc: *mut c_void, event: *const c_void, parsed: KeyEvent) -> Disposition {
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
