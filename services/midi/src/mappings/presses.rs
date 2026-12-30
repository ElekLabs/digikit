//! The source of an action in each slot, between the two tasks. The MIDI task keeps whether the source is down (`pressed`: a note that it took and that is not
//! released, or a control at 64 or above) and asks for the action (`fired`); the UI task takes the request. Each is one byte of its slot, which one store writes: a
//! request that comes again before the UI task took it is one request. The UI task clears both only while the slot is dead, when no other task reads them.
use super::{Mappings, SLOTS};
use core::sync::atomic::Ordering;

impl Mappings {
    /// A source for the action of `slot` goes down (`down`) or up. The action is asked for at the step from up to down. True when the message is taken: a note that
    /// goes up is taken only when its note on was.
    pub fn press(&self, slot: usize, down: bool, note: bool) -> bool {
        let pressed = &self.pressed[slot & (SLOTS - 1)];
        let was = pressed.load(Ordering::Relaxed) != 0;
        if !down && note && !was {
            return false;
        }
        pressed.store(u8::from(down), Ordering::Relaxed);
        // a note on is a new hit each time; a control has to come up first
        if down && (note || !was) {
            self.fired[slot & (SLOTS - 1)].store(1, Ordering::SeqCst);
        }
        true
    }

    /// Whether the action of `slot` was asked for since the last call.
    pub fn take_fired(&self, slot: usize) -> bool {
        let fired = &self.fired[slot & (SLOTS - 1)];
        if fired.load(Ordering::SeqCst) == 0 {
            return false;
        }
        fired.store(0, Ordering::SeqCst);
        true
    }

    /// The UI task, for a slot that gets another record.
    pub(super) fn forget(&self, slot: usize) {
        self.pressed[slot & (SLOTS - 1)].store(0, Ordering::Relaxed);
        self.fired[slot & (SLOTS - 1)].store(0, Ordering::Relaxed);
    }
}
