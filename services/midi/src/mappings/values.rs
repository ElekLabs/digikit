//! [`Values`]: the value that waits for each slot whose knob is a setting of a module (a parameter on no track). The MIDI task puts the latest, the UI task takes it:
//! values that come faster than the UI passes are one. A mapping that dies drops it. Each word has one writer, so no value is lost when the MIDI task preempts a take.
use super::SLOTS;
use core::sync::atomic::{AtomicI32, AtomicU16, Ordering};

/// All-zero bytes: nothing waits.
pub struct Values {
    /// The latest raw value. Written by the MIDI task.
    raws: [AtomicI32; SLOTS],
    /// The number of puts, which wraps. Written by the MIDI task, after the value.
    puts: [AtomicU16; SLOTS],
    /// The number of puts at the last take. Written by the UI task.
    taken: [AtomicU16; SLOTS],
}

impl Default for Values {
    fn default() -> Self {
        Self::new()
    }
}

impl Values {
    pub const fn new() -> Values {
        Values {
            raws: [const { AtomicI32::new(0) }; SLOTS],
            puts: [const { AtomicU16::new(0) }; SLOTS],
            taken: [const { AtomicU16::new(0) }; SLOTS],
        }
    }

    /// `raw` waits for `slot`. For the MIDI task.
    pub fn put(&self, slot: usize, raw: i32) {
        let slot = slot & (SLOTS - 1);
        self.raws[slot].store(raw, Ordering::SeqCst);
        let puts = self.puts[slot].load(Ordering::Relaxed).wrapping_add(1);
        self.puts[slot].store(puts, Ordering::SeqCst);
    }

    /// What waits, once. For the UI task.
    pub fn take(&self, slot: usize) -> Option<i32> {
        self.take_past(slot, || {})
    }

    /// [`take`](Self::take), with `between` run where a put of the MIDI task may come: after the count is read, before the value.
    fn take_past(&self, slot: usize, between: impl FnOnce()) -> Option<i32> {
        let slot = slot & (SLOTS - 1);
        let puts = self.puts[slot].load(Ordering::SeqCst);
        if puts == self.taken[slot].load(Ordering::Relaxed) {
            return None;
        }
        between();
        // a put in between gives its value now and again at the next take: setting it twice is the same
        let raw = self.raws[slot].load(Ordering::SeqCst);
        self.taken[slot].store(puts, Ordering::Relaxed);
        Some(raw)
    }

    /// Drop what waits. For the UI task.
    pub fn end(&self, slot: usize) {
        let slot = slot & (SLOTS - 1);
        let puts = self.puts[slot].load(Ordering::SeqCst);
        self.taken[slot].store(puts, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
