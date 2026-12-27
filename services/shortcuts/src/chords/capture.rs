//! `Capture`: the next chord the panel completes, taken instead of fired (docs/plans/shortcuts.md 9.2). A page that lets the user choose keys for an action starts it, and the service sees the keys before any page
//! (it is the first key subscriber), so the capture has to be here: while it is `Waiting`, every key press is claimed, no binding fires, and the chord that completes is kept for the page to read.
//!
//! A chord is the first key pressed (the hold key) and the next key pressed while it is still down (the press). For a target whose binding is a key group the press is the device's group that has the key.
//! `NO` cancels: the capture is `Cancelled` and the page sees that. One chord or a cancel ends the capture; the page reads the result and `cancel`s (or starts again) to free it.
//!
//! The capture belongs to the page that started it (its owner and id, from core/ui's answer at `start`) and ends by itself as soon as that page is no longer on top (`keep_on`, asked at each key
//! press while the capture is not idle): a page that closes, or is covered, leaves no key swallowed.
//!
//! Only the module that owns that page reads or ends it (`owner`); the check is the module calls'.
//!
//! Every verb is safe to repeat. A new `start` for the same target and shape keeps a capture that is already waiting; a different one replaces it.
use crate::key_pair::KeyPair;
use crate::key_range::KeyRange;
use crate::page::TopPage;
use dkrt_abi::binding::TargetId;
use dkrt_sdk::keys::NO;

/// Where a capture stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum CapturePhase {
    /// No capture: keys go to the bindings. (Zero, so all-zero bytes are the initial state.)
    Idle = 0,
    /// The next chord is taken.
    Waiting = 1,
    /// A chord was completed and is kept.
    Captured = 2,
    /// `NO` ended the capture.
    Cancelled = 3,
}

/// The action a capture is for: the module that declares it, the load of its file and the action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CaptureTarget {
    pub owner: u8,
    pub generation: u16,
    pub target: TargetId,
    /// The binding of the action is a key group: the press is the device's group that has the key.
    pub group: bool,
}

/// The state of one capture. All-zero bytes are `Idle`.
pub struct Capture {
    phase: CapturePhase,
    action: CaptureTarget,
    /// The page the capture was started on: the module that owns it and the hash of its id.
    page_owner: u8,
    page_scope: u32,
    /// The first key of the chord in progress (0: none down).
    hold: u8,
    keys: KeyPair,
}

impl Capture {
    pub const fn new() -> Capture {
        Capture {
            phase: CapturePhase::Idle,
            action: CaptureTarget {
                owner: 0,
                generation: 0,
                target: TargetId::new(0, 0),
                group: false,
            },
            page_owner: 0,
            page_scope: 0,
            hold: 0,
            keys: KeyPair::none(),
        }
    }

    /// Take the next chord for `target` for the page `page`, which is on top now. Repeating it while the same capture waits changes nothing; a different target or page replaces the capture (and a kept
    /// result of an earlier one).
    pub fn start(&mut self, target: CaptureTarget, page: &TopPage) {
        if self.phase == CapturePhase::Waiting && self.target() == Some(target) && self.is_for(page)
        {
            return;
        }
        *self = Capture::new();
        self.phase = CapturePhase::Waiting;
        self.page_owner = page.owner();
        self.page_scope = page.scope();
        self.action = target;
    }

    /// End the capture and forget its result: idle again. Repeating it changes nothing.
    pub fn cancel(&mut self) {
        *self = Capture::new();
    }

    /// The capture goes on only while the page it was started on is on top (`top`: core/ui's answer now); otherwise it is cancelled. Idle stays idle.
    pub fn keep_on(&mut self, top: Option<&TopPage>) {
        if self.phase != CapturePhase::Idle && !top.is_some_and(|t| self.is_for(t)) {
            self.cancel();
        }
    }

    /// The module whose page the capture was started on: the one that may read and end it (the record + 1); `None` when idle.
    pub fn owner(&self) -> Option<u8> {
        (self.phase != CapturePhase::Idle).then_some(self.page_owner)
    }

    fn is_for(&self, page: &TopPage) -> bool {
        self.page_owner == page.owner() && self.page_scope == page.scope()
    }

    pub fn phase(&self) -> CapturePhase {
        self.phase
    }

    /// Whether the next press is the capture's (it is waiting).
    pub fn is_waiting(&self) -> bool {
        self.phase == CapturePhase::Waiting
    }

    /// The action the capture is for; `None` when idle.
    pub fn target(&self) -> Option<CaptureTarget> {
        (self.phase != CapturePhase::Idle).then_some(self.action)
    }

    /// The chord that was completed; `None` unless the capture is `Captured`.
    pub fn keys(&self) -> Option<KeyPair> {
        (self.phase == CapturePhase::Captured).then_some(self.keys)
    }

    /// The logical key `key` went down while the capture waits: it is always the capture's, never a binding's. `group_of` gives the key group that has a key on this device. A press that
    /// cannot be part of the chord (the hold key again, a key that is in no group for a group target, a group that has the hold key) is claimed and changes nothing.
    pub fn press(&mut self, key: u32, group_of: impl Fn(u32) -> Option<KeyRange>) {
        if !self.is_waiting() {
            return;
        }
        if key == NO {
            self.phase = CapturePhase::Cancelled;
            self.hold = 0;
            return;
        }
        let key8 = key as u8;
        if self.hold == 0 {
            self.hold = key8;
            return;
        }
        if self.hold == key8 {
            return;
        }
        let press = if self.action.group {
            match group_of(key) {
                Some(group) => group,
                None => return,
            }
        } else {
            KeyRange::single(key8)
        };
        let keys = KeyPair::new(self.hold, press);
        if keys.is_valid() {
            self.keys = keys;
            self.phase = CapturePhase::Captured;
            self.hold = 0;
        }
    }

    /// The logical key `key` went up: a hold key that is let go is no longer held.
    pub fn release(&mut self, key: u32) {
        if self.is_waiting() && u32::from(self.hold) == key {
            self.hold = 0;
        }
    }
}

#[cfg(test)]
mod tests;

impl Default for Capture {
    fn default() -> Self {
        Self::new()
    }
}
