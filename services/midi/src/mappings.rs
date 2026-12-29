//! [`Mappings`]: the mappings of the device, [`SLOTS`] records of one size. A record is the struct a module passes (`dk_midi_mapping`) and the bytes that are saved:
//! nothing is converted on the way.
//!
//! Two tasks read it. The MIDI task only reads, and it can preempt the UI task, never the other way round. So every change takes the slot dead with one store (`live`),
//! writes it, and leaves it dead: the UI tick makes it live again when it has found the knob. The MIDI task sees a whole record or none.
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU16, AtomicU8, Ordering};
use dkrt_abi::binding::TargetId;

mod store;

/// The most mappings.
pub const SLOTS: usize = 64;

/// `Mapping::target`: an empty slot, a knob of the firmware, a knob of a module. A later version of the saved value uses other numbers, which is how it is known.
pub const EMPTY: u8 = 0;
pub const STOCK: u8 = 1;
pub const MODULE: u8 = 2;

/// The machine type a live slot needs on its track: any.
pub const ANY_MACHINE: u8 = 0x7f;
/// The highest firmware code a live slot holds (9 bits).
pub const MAX_CODE: u32 = 0x1ff;

/// One mapping.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Mapping {
    /// MIDI channel, 0..15.
    pub channel: u8,
    /// Control change number, 0..127.
    pub cc: u8,
    /// Track, from 0.
    pub track: u8,
    /// [`STOCK`] or [`MODULE`]; [`EMPTY`] in an empty slot.
    pub target: u8,
    /// The knob's value at CC value 0 and at 127; `from` may be above `to`.
    pub from: u8,
    pub to: u8,
    /// The firmware's code of a stock knob; 0 for a module's.
    pub code: u16,
    /// The knob of a module. For a stock knob the service keeps here the check of the row behind the code.
    pub param: TargetId,
}

const _: () = assert!(core::mem::size_of::<Mapping>() == 16);

impl Mapping {
    pub const NONE: Mapping = Mapping {
        channel: 0,
        cc: 0,
        track: 0,
        target: EMPTY,
        from: 0,
        to: 0,
        code: 0,
        param: TargetId::new(0, 0),
    };

    /// The same source, track and knob: a save of the one takes the place of the other. A stock knob is its code; a module's (code 0) is its ids.
    pub fn same(&self, other: &Mapping) -> bool {
        // channel, cc, track and target are the first word
        // SAFETY: a record is 16 bytes aligned to 4
        let first = |m: &Mapping| unsafe { *(m as *const Mapping).cast::<u32>() };
        first(self) == first(other)
            && self.code == other.code
            && (self.target == STOCK || self.param == other.param)
    }
}

/// The table. All-zero bytes (the file's `.bss`) are an empty one.
#[repr(C)]
pub struct Mappings {
    records: UnsafeCell<[Mapping; SLOTS]>,
    /// `code << 7 | machine`, 0 for a dead slot (no code is 0). Not saved.
    live: [AtomicU16; SLOTS],
    /// The slots from here on are empty.
    top: AtomicU8,
}

// SAFETY: one writer (the UI task), and the reader that can preempt it reads a record only while its slot is live, which no write leaves it
unsafe impl Sync for Mappings {}

impl Mappings {
    pub const fn new() -> Mappings {
        Mappings {
            records: UnsafeCell::new([Mapping::NONE; SLOTS]),
            live: [const { AtomicU16::new(0) }; SLOTS],
            top: AtomicU8::new(0),
        }
    }

    /// The slots that may hold a mapping: `0 .. top`.
    pub fn top(&self) -> usize {
        usize::from(self.top.load(Ordering::Acquire))
    }

    fn at(&self, slot: usize) -> *mut Mapping {
        // SAFETY: the mask keeps the place inside the array
        unsafe { self.records.get().cast::<Mapping>().add(slot & (SLOTS - 1)) }
    }

    /// The record in `slot`. The reference is for reading it at once: not to be held over a write, or over a call that may block.
    pub fn record(&self, slot: usize) -> &Mapping {
        // SAFETY: a place of the array; see `Sync`
        unsafe { &*self.at(slot) }
    }

    /// The code and machine of a live slot, as one word: `code << 7 | machine`; 0 for a dead one.
    #[inline]
    pub fn live(&self, slot: usize) -> u16 {
        self.live[slot & (SLOTS - 1)].load(Ordering::Acquire)
    }

    /// Make `slot` live or dead (word 0), with one store.
    pub fn set_live(&self, slot: usize, word: u16) {
        self.live[slot & (SLOTS - 1)].store(word, Ordering::SeqCst);
    }

    /// The word of a live slot; 0 for a code that does not fit, which stays dead.
    pub fn word(code: u32, machine: u8) -> u16 {
        if code > MAX_CODE {
            return 0;
        }
        (code as u16) << 7 | u16::from(machine & ANY_MACHINE)
    }

    /// Take every module knob dead, before its module's rows go.
    pub fn kill_modules(&self) {
        for slot in 0..self.top() {
            if self.record(slot).target == MODULE {
                self.set_live(slot, 0);
            }
        }
    }

    /// Write `record` to `slot`. The slot is dead from the first store on and stays dead.
    fn write(&self, slot: usize, record: &Mapping) {
        self.set_live(slot, 0);
        // SAFETY: the UI task, and the slot is dead
        unsafe { self.at(slot).write_volatile(*record) };
        // `top` only grows until the next load: an empty slot below it is skipped as a dead one
        if slot >= self.top() {
            self.top.store(slot as u8 + 1, Ordering::Release);
        }
    }
}

impl Default for Mappings {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
