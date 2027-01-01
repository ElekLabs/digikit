//! [`Mappings`]: the mappings of the device, [`SLOTS`] records of one size. A record is the struct a module passes (`dk_midi_mapping`) and the bytes that are saved:
//! nothing is converted on the way.
//!
//! Two tasks read it. The MIDI task only reads, and it can preempt the UI task, never the other way round. So every change takes the slot dead with one store (`live`),
//! writes it, and leaves it dead: the UI tick makes it live again when it has found the knob. The MIDI task sees a whole record or none.
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU16, Ordering};

mod presses;
mod record;
mod store;
mod values;

pub use crate::source::{CC, EMPTY, NOTE, NRPN};
pub use presses::Presses;
pub use record::{Mapping, ACTION, MODULE, STOCK};
pub use values::Values;

/// The most mappings.
pub const SLOTS: usize = 64;

/// The machine type a live slot needs on its track: any.
pub const ANY_MACHINE: u8 = 0x7f;
/// The highest firmware code a mapping holds (9 bits).
pub const MAX_CODE: u32 = 0x1ff;

/// The table. All-zero bytes (the file's `.bss`) are an empty one.
#[repr(C)]
pub struct Mappings {
    records: UnsafeCell<[Mapping; SLOTS]>,
    /// `code << 7 | machine`, 0 for a dead slot (no code is 0). Not saved.
    live: [AtomicU16; SLOTS],
    /// What the sources of the actions do now. Not saved.
    presses: Presses,
    /// What waits for the settings of modules. Not saved.
    values: Values,
}

// SAFETY: one writer (the UI task), and the reader that can preempt it reads a record only while its slot is live, which no write leaves it
unsafe impl Sync for Mappings {}

impl Mappings {
    pub const fn new() -> Mappings {
        Mappings {
            records: UnsafeCell::new([Mapping::NONE; SLOTS]),
            live: [const { AtomicU16::new(0) }; SLOTS],
            presses: Presses::new(),
            values: Values::new(),
        }
    }

    #[inline(always)]
    fn at(&self, slot: usize) -> *mut Mapping {
        // SAFETY: the mask keeps the place inside the array
        unsafe { self.records.get().cast::<Mapping>().add(slot & (SLOTS - 1)) }
    }

    /// The record in `slot`. The reference is for reading it at once: not to be held over a write, or over a call that may block.
    #[inline(always)]
    pub fn record(&self, slot: usize) -> &Mapping {
        // SAFETY: a place of the array; see `Sync`
        unsafe { &*self.at(slot) }
    }

    /// The first slot from `from` on with the source `source` (`kind << 4 | channel`) and `number`, live or dead. One 16-bit compare a slot: every message without a
    /// mapping pays this walk.
    #[inline]
    pub fn next_of(&self, from: usize, source: u8, number: u16) -> Option<usize> {
        let mut at = self
            .records
            .get()
            .cast::<Mapping>()
            .cast_const()
            .wrapping_add(from);
        for slot in from..SLOTS {
            // SAFETY: `slot` is below `SLOTS`
            if unsafe { (*at).number == number && (*at).source == source } {
                return Some(slot);
            }
            at = at.wrapping_add(1);
        }
        None
    }

    /// The code and machine of a live slot, as one word: `code << 7 | machine`; 0 for a dead one.
    #[inline(always)]
    pub fn live(&self, slot: usize) -> u16 {
        self.live[slot & (SLOTS - 1)].load(Ordering::Acquire)
    }

    /// Make `slot` live or dead (word 0), with one store. A mapping that dies, however it does, takes its presses with it.
    #[inline(always)]
    pub fn set_live(&self, slot: usize, word: u16) {
        self.live[slot & (SLOTS - 1)].store(word, Ordering::SeqCst);
        // after the store: the MIDI task presses no dead slot
        if word == 0 {
            self.presses.end(slot);
            self.values.end(slot);
        }
    }

    pub fn values(&self) -> &Values {
        &self.values
    }

    pub fn presses(&self) -> &Presses {
        &self.presses
    }

    /// The word of a live slot; 0 for a code that does not fit, which stays dead.
    #[inline(always)]
    pub fn word(code: u32, machine: u8) -> u16 {
        if code > MAX_CODE {
            return 0;
        }
        (code as u16) << 7 | u16::from(machine & ANY_MACHINE)
    }

    /// Take every knob and action of a module dead, before its module's rows go; whether one of them was live.
    pub fn kill_modules(&self) -> bool {
        let mut was = false;
        let mut slot = 0;
        while slot < SLOTS {
            if matches!(self.record(slot).target_kind(), MODULE | ACTION) {
                was |= self.live(slot) != 0;
                self.set_live(slot, 0);
            }
            slot += 1;
        }
        was
    }

    /// Write `record` to `slot`. The slot is dead from the first store on and stays dead.
    #[inline(never)]
    fn write(&self, slot: usize, record: &Mapping) {
        self.set_live(slot, 0);
        // SAFETY: the UI task, and the slot is dead
        unsafe {
            self.at(slot)
                .cast::<[u32; 4]>()
                .write_volatile(*record.words())
        };
    }
}

impl Default for Mappings {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
