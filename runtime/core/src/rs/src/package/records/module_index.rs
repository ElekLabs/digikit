//! The index of the module records: `REC_CEIL` slots, each null or the record at the tail of that module's arena block. The one place a record's address is kept; every other
//! user looks it up per call, so no pointer outlives a block.
//!
//! The MIDI task reads a record's settings part (`module_ui`) under the interrupt mask. `enroll` and `release` store under the same mask, so the task sees a record whole or not at
//! all.

use super::module_record::ModuleRecord;
use crate::package::resident::platform;
use core::ptr::{addr_of_mut, null_mut};
use dkrt_abi::REC_CEIL;

pub(crate) struct ModuleIndex {
    slots: [*mut ModuleRecord; REC_CEIL],
}

impl ModuleIndex {
    pub(crate) const EMPTY: ModuleIndex = ModuleIndex {
        slots: [null_mut(); REC_CEIL],
    };

    /// The record of module `rec`: `None` when the slot is empty, the number is out of range or the record no longer holds its magic.
    pub(crate) unsafe fn get(&self, rec: usize) -> Option<&'static mut ModuleRecord> {
        let at = *self.slots.get(rec)?;
        let r = at.as_mut()?;
        r.is_live().then_some(r)
    }

    /// The raw slot, for the table check: a record that does not hold its magic still shows.
    pub(crate) fn slot(&self, rec: usize) -> *mut ModuleRecord {
        self.slots.get(rec).copied().unwrap_or(null_mut())
    }

    /// Publish the record at `at` for module `rec`: the last store of a placement, after every field of the record is written. An image-less record already in the slot is
    /// replaced, and its block address is returned for the caller to free: the module has loaded after all. A record with an image is never in a slot that is loaded into.
    pub(crate) unsafe fn enroll(&mut self, rec: usize, at: *mut ModuleRecord) -> Option<u32> {
        if rec >= REC_CEIL {
            return None;
        }
        let mask = platform::irq_mask();
        let freed = match self.slots[rec].as_mut() {
            Some(old) if old.is_imageless() && old.is_live() => {
                old.clear_magic();
                Some(old.block())
            }
            _ => None,
        };
        self.slots[rec] = at;
        platform::irq_restore(mask);
        freed
    }

    /// Withdraw module `rec`'s record before its block is freed: the magic is cleared and the slot emptied under the mask. `true` when there was a record.
    pub(crate) unsafe fn release(&mut self, rec: usize) -> bool {
        if rec >= REC_CEIL {
            return false;
        }
        let mask = platform::irq_mask();
        let had = match self.slots[rec].as_mut() {
            Some(r) => {
                r.clear_magic();
                true
            }
            None => false,
        };
        self.slots[rec] = null_mut();
        platform::irq_restore(mask);
        had
    }

    /// Every enrolled record, in record order.
    pub(crate) unsafe fn each(&self, mut f: impl FnMut(&'static mut ModuleRecord)) {
        for rec in 0..REC_CEIL {
            if let Some(r) = self.get(rec) {
                f(r);
            }
        }
    }

    /// Test only: no record enrolled.
    #[cfg(test)]
    pub(crate) fn reset(&mut self) {
        self.slots = [null_mut(); REC_CEIL];
    }
}

static mut INDEX: ModuleIndex = ModuleIndex::EMPTY;

/// The index of the device: one static, written by the loader on the UI task.
pub(crate) fn index() -> &'static mut ModuleIndex {
    unsafe { &mut *addr_of_mut!(INDEX) }
}

#[cfg(test)]
mod tests;
