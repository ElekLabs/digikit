//! DroppedReleases: the store of the key releases that the firmware's button decoder drops.

use crate::count::Count;
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::sync::atomic::{compiler_fence, Ordering};

/// The slots: the dropped releases that can wait for the UI task at once. A person cannot release sixteen swallowed keys before the UI task has run once.
pub const DROPPED_SLOTS: usize = 16;

/// The type byte of a record that the UI queue carries and every dispatch of the firmware skips (finding 220, "The UI event queue and its dispatch"). The platform's UI loop takes these.
pub const DROPPED_TYPE: u8 = 0x80;

/// A dropped release, as the record of the firmware's UI queue (16 bytes, the layout of a key record: type at +0, code at +4, flags at +8, time at +0xc). The UI queue holds a pointer to it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Record {
    kind: u8,
    unused: [u8; 3],
    code: u32,
    flags: u32,
    time: u32,
}

const _: () = assert!(core::mem::size_of::<Record>() == 16);

/// What a taken record held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dropped {
    pub code: u32,
    pub flags: u32,
}

/// The counters of the store, in the order the info table publishes them. One writer each: `lost` the interrupt, `delivered` the UI task.
#[repr(C)]
pub struct DroppedCounters {
    /// Releases dropped because every slot was in use: their keys stay stale (counted `stale` at the next down).
    lost: Count,
    /// Records taken and handed to the walk.
    delivered: Count,
}

impl DroppedCounters {
    /// How many counters, the length of the published table.
    pub const WORDS: usize = 2;
}

/// The records of the dropped releases between the decoder's interrupt and the UI task's pop.
///
/// **Contexts and why no lock is needed.** [`post`](Self::post) runs in the panel interrupt (the decoder, one at a time) and [`take`](Self::take) in the UI task. A slot is written only by
/// `post`, while it is free, and freed only by `take`, after its contents were read; the in-use byte is stored last by the one and first-after-read by the other, so the two never touch a slot
/// at once, and an interrupt that arrives while `take` runs only uses another slot.
///
/// **A slot is freed at the pop, never at the push**: the UI queue holds a pointer to the slot until then, so a pointer in the queue is never to a reused slot. A taken or foreign pointer is a
/// no-op, so a repeated `take` is safe.
#[repr(C)]
pub struct DroppedReleases {
    counters: DroppedCounters,
    in_use: [UnsafeCell<u8>; DROPPED_SLOTS],
    /// Whether the UI task has been told of the first lost release (UI task only).
    loss_reported: UnsafeCell<bool>,
    records: [UnsafeCell<Record>; DROPPED_SLOTS],
}

// SAFETY: the contexts above: the interrupt and the UI task never touch a slot at once, and the counters have one writer each.
unsafe impl Sync for DroppedReleases {}

impl DroppedReleases {
    pub const fn new() -> Self {
        Self {
            counters: DroppedCounters {
                lost: Count::new(),
                delivered: Count::new(),
            },
            in_use: [const { UnsafeCell::new(0) }; DROPPED_SLOTS],
            loss_reported: UnsafeCell::new(false),
            records: [const {
                UnsafeCell::new(Record {
                    kind: 0,
                    unused: [0; 3],
                    code: 0,
                    flags: 0,
                    time: 0,
                })
            }; DROPPED_SLOTS],
        }
    }

    /// Where the published table of counter words starts, for a store at `store`.
    pub const fn counter_words(store: *const Self) -> *const u32 {
        store
            .cast::<u8>()
            .wrapping_add(core::mem::offset_of!(Self, counters))
            .cast()
    }

    /// Takes a free slot and fills it with a record of type [`DROPPED_TYPE`] for the key `code`, with the decoder's `flags` and `time`: the record to push on the UI queue.
    /// With every slot in use it counts a lost release and returns `None`. Interrupt only.
    pub fn post(&self, code: u32, flags: u32, time: u32) -> Option<*const c_void> {
        let Some(index) = (0..DROPPED_SLOTS).find(|&index| self.in_use(index) == 0) else {
            self.counters.lost.bump();
            return None;
        };
        // SAFETY: the slot is free, so the UI task does not read it and no other `post` runs.
        unsafe {
            self.records[index].get().write(Record {
                kind: DROPPED_TYPE,
                unused: [0; 3],
                code,
                flags,
                time,
            });
        }
        compiler_fence(Ordering::SeqCst);
        self.set_in_use(index, 1);
        Some(self.records[index].get().cast::<c_void>().cast_const())
    }

    /// The release that the record `record` holds, and its slot is free again. `None`, with nothing changed, for a pointer that is not an in-use slot of this store: a slot taken already or
    /// a record of the firmware. UI task only.
    pub fn take(&self, record: *const c_void) -> Option<Dropped> {
        let index = self.slot_of(record)?;
        if self.in_use(index) == 0 {
            return None;
        }
        // SAFETY: the slot is in use, so `post` does not write it until it is freed below.
        let held = unsafe { self.records[index].get().read() };
        compiler_fence(Ordering::SeqCst);
        self.set_in_use(index, 0);
        self.counters.delivered.bump();
        Some(Dropped {
            code: held.code,
            flags: held.flags,
        })
    }

    /// The count of lost releases the first time this is called after one was lost, and `None` every other time: the one moment to log a full store (the interrupt cannot log, and the
    /// counter keeps counting). UI task only.
    pub fn first_loss(&self) -> Option<u32> {
        let lost = self.lost();
        // SAFETY: the flag is read and written in the UI task only.
        let reported = unsafe { &mut *self.loss_reported.get() };
        if lost == 0 || *reported {
            return None;
        }
        *reported = true;
        Some(lost)
    }

    /// Releases lost for want of a slot.
    pub fn lost(&self) -> u32 {
        self.counters.lost.get()
    }

    /// Records taken.
    pub fn delivered(&self) -> u32 {
        self.counters.delivered.get()
    }

    /// Slots in use now.
    pub fn pending(&self) -> usize {
        (0..DROPPED_SLOTS)
            .filter(|&index| self.in_use(index) != 0)
            .count()
    }

    fn slot_of(&self, record: *const c_void) -> Option<usize> {
        // ast-grep-ignore: no-raw-device-address -- the offset of a record inside this array, no device address: the same code as before
        let first = self.records.as_ptr() as usize;
        let offset = (record as usize).checked_sub(first)?;
        let size = core::mem::size_of::<Record>();
        (offset % size == 0 && offset / size < DROPPED_SLOTS).then_some(offset / size)
    }

    fn in_use(&self, index: usize) -> u8 {
        // SAFETY: a byte, read in place; the other context stores whole bytes.
        unsafe { self.in_use[index].get().read_volatile() }
    }

    fn set_in_use(&self, index: usize, value: u8) {
        // SAFETY: as `in_use`.
        unsafe { self.in_use[index].get().write_volatile(value) }
    }
}

impl Default for DroppedReleases {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
