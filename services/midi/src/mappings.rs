//! [`Mappings`]: the mappings of the device, [`SLOTS`] records of one size. A record is the struct a module passes (`dk_midi_mapping`) and the bytes that are saved:
//! nothing is converted on the way.
//!
//! Two tasks read it. The MIDI task only reads, and it can preempt the UI task, never the other way round. So every change takes the slot dead with one store (`live`),
//! writes it, and leaves it dead: the UI tick makes it live again when it has found the knob. The MIDI task sees a whole record or none.
use crate::source;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU16, AtomicU8, Ordering};
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::TrackLimits;

mod presses;
mod store;

/// The most mappings.
pub const SLOTS: usize = 64;

/// The kind of a source, the high nibble of `Mapping::source`: an empty slot, a control change, an NRPN, a note.
pub const EMPTY: u8 = 0;
pub const CC: u8 = 1;
pub const NRPN: u8 = 2;
pub const NOTE: u8 = 3;
/// The kind of a target, the high 3 bits of `Mapping::target`: a knob of the firmware, a knob of a module, an action of a module.
pub const STOCK: u8 = 1;
pub const MODULE: u8 = 2;
pub const ACTION: u8 = 3;

/// The machine type a live slot needs on its track: any.
pub const ANY_MACHINE: u8 = 0x7f;
/// The highest firmware code a mapping holds (9 bits).
pub const MAX_CODE: u32 = 0x1ff;

/// One mapping. The order of the fields is the saved order; `number` and `source` come first, for the walk of a message.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Mapping {
    /// The number of the source: a control change or note number, 0 to 127, or an NRPN number (14 bits).
    pub number: u16,
    /// `kind << 4 | channel`.
    pub source: u8,
    /// `kind << 5 | track`.
    pub target: u8,
    /// The knob's value at CC value 0 and at 127; `from` may be above `to`.
    pub from: u8,
    pub to: u8,
    /// The firmware's code of a stock knob; 0 for a module's.
    pub code: u16,
    /// The knob or action of a module. For a stock knob the service keeps here the check of the row behind the code.
    pub param: TargetId,
}

const _: () = assert!(core::mem::size_of::<Mapping>() == 16);

impl Mapping {
    pub const NONE: Mapping = Mapping {
        number: 0,
        source: 0,
        target: 0,
        from: 0,
        to: 0,
        code: 0,
        param: TargetId::new(0, 0),
    };

    /// The record as its bytes, in four words: how it is compared and written.
    #[inline(always)]
    fn words(&self) -> &[u32; 4] {
        // SAFETY: a record is 16 bytes aligned to 4, with no padding
        unsafe { &*(self as *const Mapping).cast() }
    }

    #[inline(always)]
    pub fn source_kind(&self) -> u8 {
        self.source >> 4
    }

    #[inline(always)]
    pub fn target_kind(&self) -> u8 {
        self.target >> 5
    }

    #[inline(always)]
    pub fn track(&self) -> u32 {
        u32::from(self.target & 0x1f)
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.source_kind() == EMPTY
    }

    /// Whether this version can use the record: the one rule of a save and of a load. Another record in the store is damaged, or of a later version: it stays as it
    /// is, dead, until it is deleted.
    pub fn valid(&self, limits: &TrackLimits) -> bool {
        self.kinds_fit()
            && limits.writable(self.track())
            && source::number_fits(self.source_kind(), self.number)
            && (self.from | self.to) <= 127
            && u32::from(self.code) <= MAX_CODE
    }

    /// A control change or an NRPN sets a knob or runs an action; a note runs an action.
    #[inline(always)]
    pub fn kinds_fit(&self) -> bool {
        match self.source_kind() {
            CC | NRPN => matches!(self.target_kind(), STOCK | MODULE | ACTION),
            NOTE => self.target_kind() == ACTION,
            _ => false,
        }
    }

    /// The same source, track and knob: a save of the one takes the place of the other. A stock knob is its code; a module's (code 0) is its ids.
    pub fn same(&self, other: &Mapping) -> bool {
        // number, source and target are the first word
        self.words()[0] == other.words()[0]
            && self.code == other.code
            && (self.target_kind() == STOCK || self.param == other.param)
    }
}

impl PartialEq for Mapping {
    fn eq(&self, other: &Mapping) -> bool {
        self.words() == other.words()
    }
}

impl Eq for Mapping {}

/// The table. All-zero bytes (the file's `.bss`) are an empty one.
#[repr(C)]
pub struct Mappings {
    records: UnsafeCell<[Mapping; SLOTS]>,
    /// `code << 7 | machine`, 0 for a dead slot (no code is 0). Not saved.
    live: [AtomicU16; SLOTS],
    /// The state of an action's source in each slot, see `presses.rs`. Not saved.
    pressed: [AtomicU8; SLOTS],
    fired: [AtomicU8; SLOTS],
}

// SAFETY: one writer (the UI task), and the reader that can preempt it reads a record only while its slot is live, which no write leaves it
unsafe impl Sync for Mappings {}

impl Mappings {
    pub const fn new() -> Mappings {
        Mappings {
            records: UnsafeCell::new([Mapping::NONE; SLOTS]),
            live: [const { AtomicU16::new(0) }; SLOTS],
            pressed: [const { AtomicU8::new(0) }; SLOTS],
            fired: [const { AtomicU8::new(0) }; SLOTS],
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

    /// Make `slot` live or dead (word 0), with one store.
    #[inline(always)]
    pub fn set_live(&self, slot: usize, word: u16) {
        self.live[slot & (SLOTS - 1)].store(word, Ordering::SeqCst);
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
        self.forget(slot);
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
