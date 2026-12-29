//! One bank of the sample table: the counters of a window and a hash table from a code address to its count, in memory that the owner gives.
//! The interrupt is its only writer while the bank is active, the owner after that.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Slots of a bank; a power of two.
pub const SLOTS: usize = 2048;
/// Slots that one sample looks at before it is dropped.
pub const PROBES: usize = 8;

/// The counters of a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// All samples of the window.
    pub taken: u32,
    /// Samples in an idle loop; they are in no row.
    pub idle: u32,
    /// Samples that interrupted an interrupt handler.
    pub handler: u32,
    /// Samples with an address outside RAM; they are in no row.
    pub outside: u32,
    /// Samples that found no slot; they are in no row.
    pub dropped: u32,
}

/// Where a sample goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Code(u32),
    Idle,
    Outside,
}

#[repr(C)]
struct Slot {
    addr: AtomicU32,
    count: AtomicU32,
}

#[repr(C)]
pub struct Bank {
    taken: AtomicU32,
    idle: AtomicU32,
    handler: AtomicU32,
    outside: AtomicU32,
    dropped: AtomicU32,
    slots: [Slot; SLOTS],
}

/// A load and a store: the ColdFire has no atomic add, and a counter has one writer.
#[inline(always)]
fn bump(word: &AtomicU32) {
    word.store(word.load(Relaxed).wrapping_add(1), Relaxed);
}

impl Bank {
    /// Count one sample; `in_handler`: it interrupted an interrupt handler.
    #[inline(always)]
    pub fn record(&self, sample: Sample, in_handler: bool) {
        bump(&self.taken);
        if in_handler {
            bump(&self.handler);
        }
        match sample {
            Sample::Idle => bump(&self.idle),
            Sample::Outside => bump(&self.outside),
            Sample::Code(addr) => self.count(addr),
        }
    }

    #[inline(always)]
    fn count(&self, addr: u32) {
        let mut at = ((addr ^ (addr >> 11)) >> 1) as usize;
        for _ in 0..PROBES {
            let slot = &self.slots[at & (SLOTS - 1)];
            let held = slot.addr.load(Relaxed);
            if held == addr {
                return bump(&slot.count);
            }
            if held == 0 {
                slot.addr.store(addr, Relaxed);
                slot.count.store(1, Relaxed);
                return;
            }
            at += 1;
        }
        bump(&self.dropped);
    }

    pub fn counts(&self) -> Counts {
        Counts {
            taken: self.taken.load(Relaxed),
            idle: self.idle.load(Relaxed),
            handler: self.handler.load(Relaxed),
            outside: self.outside.load(Relaxed),
            dropped: self.dropped.load(Relaxed),
        }
    }

    /// Move the used slots to the front and answer how many there are: the rows of a closed window. The table is no hash table
    /// after this, until [`Bank::clear`].
    pub fn compact(&self) -> usize {
        let mut rows = 0;
        for slot in &self.slots {
            let addr = slot.addr.load(Relaxed);
            if addr != 0 {
                let count = slot.count.load(Relaxed);
                self.slots[rows].addr.store(addr, Relaxed);
                self.slots[rows].count.store(count, Relaxed);
                rows += 1;
            }
        }
        rows
    }

    /// Row `at` of a compacted bank: address and count.
    pub fn row(&self, at: usize) -> (u32, u32) {
        let slot = &self.slots[at];
        (slot.addr.load(Relaxed), slot.count.load(Relaxed))
    }

    /// Empty the bank. Also makes a bank of memory that was never set.
    pub fn clear(&self) {
        for word in [
            &self.taken,
            &self.idle,
            &self.handler,
            &self.outside,
            &self.dropped,
        ] {
            word.store(0, Relaxed);
        }
        for slot in &self.slots {
            slot.addr.store(0, Relaxed);
            slot.count.store(0, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests;
