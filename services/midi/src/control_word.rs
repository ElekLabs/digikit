//! [`ControlWord`]: the one word that the two tasks share while LEARN waits for a control. The UI task arms and empties it; the MIDI task, which can preempt the UI
//! task and never the other way round, puts the channel and number of a control change in it.
use core::sync::atomic::{AtomicU32, Ordering};

/// The word of a control that was caught: this bit, the channel in bits 8 to 11, the number in bits 0 to 6.
const CAUGHT: u32 = 0x1_0000;
const ARMED: u32 = 1;

#[derive(Default)]
pub struct ControlWord(AtomicU32);

/// Whether LEARN may take a control change number for the knob of a controller. Not data entry (6, 38) and its steps (96, 97), not the numbers of NRPN and RPN
/// (98 to 101) and not the mode messages (120 to 127): a knob that sends NRPN would else be learned as CC 6, and the data entry of its channel would be lost to the
/// firmware. A mapping saved by hand may use them.
#[inline(always)]
pub fn is_knob_number(number: u8) -> bool {
    !matches!(number, 6 | 38 | 96..=101 | 120..)
}

impl ControlWord {
    pub const fn new() -> ControlWord {
        ControlWord(AtomicU32::new(0))
    }

    /// Wait for the next control; one caught before is dropped.
    pub fn arm(&self) {
        self.0.store(ARMED, Ordering::SeqCst);
    }

    /// Wait no more.
    pub fn disarm(&self) {
        self.0.store(0, Ordering::SeqCst);
    }

    /// MIDI task: a control change (status byte, number, value). True when it was caught: then it sets nothing.
    #[inline(always)]
    pub fn catch(&self, message: [u8; 3]) -> bool {
        let [status, number, _] = message;
        if self.0.load(Ordering::Relaxed) != ARMED || !is_knob_number(number) {
            return false;
        }
        let word = CAUGHT | u32::from(status & 0xf) << 8 | u32::from(number & 0x7f);
        self.0.store(word, Ordering::SeqCst);
        true
    }

    /// UI task: the channel and number that were caught, once.
    pub fn take(&self) -> Option<(u8, u8)> {
        let word = self.0.load(Ordering::SeqCst);
        if word < CAUGHT {
            return None;
        }
        self.disarm();
        Some(((word >> 8) as u8 & 0xf, word as u8 & 0x7f))
    }
}

#[cfg(test)]
mod tests;
