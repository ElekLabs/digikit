//! [`Presses`]: what the source of each slot's action does, between the two tasks. The MIDI task keeps whether the source is down (a note that it took and that is
//! not released, or a control at 64 or above) and asks for the action; the UI task takes the request. Each is one byte of its slot, which one store writes: a request
//! that comes again before the UI task took it is one request. A mapping that dies ends both ([`end`](Presses::end)), when no other task reads them.
use super::SLOTS;
use core::sync::atomic::{AtomicU8, Ordering};

/// All-zero bytes: nothing is down and nothing is asked.
#[derive(Default)]
pub struct Presses {
    down: Bytes,
    asked: Bytes,
}

struct Bytes([AtomicU8; SLOTS]);

impl Default for Bytes {
    fn default() -> Bytes {
        Bytes([const { AtomicU8::new(0) }; SLOTS])
    }
}

impl Bytes {
    fn of(&self, slot: usize) -> &AtomicU8 {
        &self.0[slot & (SLOTS - 1)]
    }
}

impl Presses {
    pub const fn new() -> Presses {
        Presses {
            down: Bytes([const { AtomicU8::new(0) }; SLOTS]),
            asked: Bytes([const { AtomicU8::new(0) }; SLOTS]),
        }
    }

    /// A source for the action of `slot` goes down (`down`) or up. The action is asked for at the step from up to down. True when the message is taken: a note that
    /// goes up is taken only when its note on was.
    pub fn press(&self, slot: usize, down: bool, note: bool) -> bool {
        let held = self.down.of(slot);
        let was = held.load(Ordering::Relaxed) != 0;
        if !down && note && !was {
            return false;
        }
        held.store(u8::from(down), Ordering::Relaxed);
        // a note on is a new hit each time; a control has to come up first
        if down && (note || !was) {
            self.asked.of(slot).store(1, Ordering::SeqCst);
        }
        true
    }

    /// Whether the action of `slot` was asked for since the last call.
    pub fn take(&self, slot: usize) -> bool {
        let asked = self.asked.of(slot);
        if asked.load(Ordering::SeqCst) == 0 {
            return false;
        }
        asked.store(0, Ordering::SeqCst);
        true
    }

    /// The mapping of `slot` dies: its source is not down and its action is not asked for.
    pub fn end(&self, slot: usize) {
        self.down.of(slot).store(0, Ordering::Relaxed);
        self.asked.of(slot).store(0, Ordering::Relaxed);
    }
}
