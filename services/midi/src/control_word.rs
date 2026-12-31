//! [`ControlWord`]: the one word that the two tasks share while LEARN waits for a control. The UI task arms and empties it; the MIDI task, which can preempt the UI
//! task and never the other way round, puts the source and number of a [`Control`] in it.
use crate::source::Control;
use core::sync::atomic::{AtomicU32, Ordering};

/// The word of a control that was caught: this bit, the source (`kind << 4 | channel`) in bits 16 to 23, the number in bits 0 to 13.
const CAUGHT: u32 = 0x100_0000;
const ARMED: u32 = 1;
/// Armed for a note on too: what is selected is an action.
const ARMED_ACTION: u32 = 2;

#[derive(Default)]
pub struct ControlWord(AtomicU32);

impl ControlWord {
    pub const fn new() -> ControlWord {
        ControlWord(AtomicU32::new(0))
    }

    /// Wait for the next control; one caught before is dropped. `action`: it is for an action.
    pub fn arm(&self, action: bool) {
        let word = if action { ARMED_ACTION } else { ARMED };
        self.0.store(word, Ordering::SeqCst);
    }

    /// Wait no more.
    pub fn disarm(&self) {
        self.0.store(0, Ordering::SeqCst);
    }

    /// MIDI task: a control. True when it was caught: then it does nothing else.
    #[inline(always)]
    pub fn catch(&self, control: &Control) -> bool {
        let armed = self.0.load(Ordering::Relaxed);
        if (armed != ARMED && armed != ARMED_ACTION) || !control.learnable(armed == ARMED_ACTION) {
            return false;
        }
        let word = CAUGHT | u32::from(control.source) << 16 | u32::from(control.number);
        self.0.store(word, Ordering::SeqCst);
        true
    }

    /// UI task: the source and number that were caught, once.
    pub fn take(&self) -> Option<(u8, u16)> {
        let word = self.0.load(Ordering::SeqCst);
        if word < CAUGHT {
            return None;
        }
        self.disarm();
        Some(((word >> 16) as u8, word as u16))
    }
}

#[cfg(test)]
mod tests;
