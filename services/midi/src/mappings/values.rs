//! [`Values`]: the value that waits for each slot whose knob is a setting of a module (a parameter on no track). The MIDI task puts the latest, the UI task takes it:
//! values that come faster than the UI passes are one. A mapping that dies drops it.
use super::SLOTS;
use core::sync::atomic::{AtomicU32, Ordering};

/// All-zero bytes: nothing waits. A word holds the raw value plus 1.
pub struct Values([AtomicU32; SLOTS]);

impl Default for Values {
    fn default() -> Self {
        Self::new()
    }
}

impl Values {
    pub const fn new() -> Values {
        Values([const { AtomicU32::new(0) }; SLOTS])
    }

    fn of(&self, slot: usize) -> &AtomicU32 {
        &self.0[slot & (SLOTS - 1)]
    }

    /// `raw`, 0 or more, waits for `slot`.
    pub fn put(&self, slot: usize, raw: i32) {
        self.of(slot).store(raw as u32 + 1, Ordering::SeqCst);
    }

    /// What waits, once.
    pub fn take(&self, slot: usize) -> Option<i32> {
        let word = self.of(slot);
        let held = word.load(Ordering::SeqCst);
        if held == 0 {
            return None;
        }
        word.store(0, Ordering::SeqCst);
        Some(held as i32 - 1)
    }

    pub fn end(&self, slot: usize) {
        self.of(slot).store(0, Ordering::Relaxed);
    }
}
