//! The index of the module records: `REC_CEIL` slots, each null or the record at the tail of that module's arena block. The slots are the resident core's (`DKRT_INDEX`, reached
//! through the resident table), which reads an entry through its slot after it checks the address and the magic; this is the one place that writes them. Every other user looks a
//! record up per call, so no pointer outlives a block.
//!
//! The MIDI task reads a record's settings part (`module_ui`) under the interrupt mask, and the resident core reads entries from any task. `enroll` and `release` store under
//! the same mask, so a reader sees a record whole or not at all.

use super::module_record::ModuleRecord;
use crate::package::resident::{platform, state};
use core::ptr::null_mut;
use dkrt_abi::module::ModuleEntry;
use dkrt_abi::REC_CEIL;

/// The slots as the table gives them; a copy of the pointer, so it is the one index wherever it is made.
#[derive(Clone, Copy)]
pub(crate) struct ModuleIndex {
    slots: *mut [*mut ModuleEntry; REC_CEIL],
}

impl ModuleIndex {
    /// The index over `slots`, which must outlive every use (the resident's `DKRT_INDEX`, or a test's array).
    pub(crate) const fn over(slots: *mut [*mut ModuleEntry; REC_CEIL]) -> ModuleIndex {
        ModuleIndex { slots }
    }

    unsafe fn slot(&self, rec: usize) -> *mut *mut ModuleEntry {
        if rec < REC_CEIL {
            (self.slots as *mut *mut ModuleEntry).add(rec)
        } else {
            null_mut()
        }
    }

    /// The record of module `rec`: `None` when the slot is empty, the number is out of range or the record no longer holds its magic.
    pub(crate) unsafe fn get(&self, rec: usize) -> Option<&'static mut ModuleRecord> {
        let at = self.slot(rec).as_ref().copied()?;
        let r = (at as *mut ModuleRecord).as_mut()?;
        r.is_live().then_some(r)
    }

    /// The raw slot, for the table check: a record that does not hold its magic still shows.
    pub(crate) unsafe fn raw(&self, rec: usize) -> *mut ModuleRecord {
        self.slot(rec)
            .as_ref()
            .map_or(null_mut(), |at| *at as *mut ModuleRecord)
    }

    /// Publish the record at `at` for module `rec`: the last store of a placement, after every field of the record is written. An image-less record already in the slot is
    /// replaced, and its block address is returned for the caller to free: the module has loaded after all. A record with an image is never in a slot that is loaded into.
    pub(crate) unsafe fn enroll(&mut self, rec: usize, at: *mut ModuleRecord) -> Option<u32> {
        let slot = self.slot(rec);
        if slot.is_null() {
            return None;
        }
        let mask = platform::irq_mask();
        let freed = match self.get(rec) {
            Some(old) if old.is_imageless() => {
                old.clear_magic();
                Some(old.block())
            }
            _ => None,
        };
        *slot = at as *mut ModuleEntry;
        platform::irq_restore(mask);
        freed
    }

    /// Withdraw module `rec`'s record before its block is freed: the magic is cleared and the slot emptied under the mask. `true` when there was a record.
    pub(crate) unsafe fn release(&mut self, rec: usize) -> bool {
        let slot = self.slot(rec);
        if slot.is_null() {
            return false;
        }
        let mask = platform::irq_mask();
        let had = match (*slot as *mut ModuleRecord).as_mut() {
            Some(r) => {
                r.clear_magic();
                true
            }
            None => false,
        };
        *slot = null_mut();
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
    pub(crate) unsafe fn reset(&mut self) {
        *self.slots = [null_mut(); REC_CEIL];
    }
}

/// The index of the device: the resident's `DKRT_INDEX`, written by the loader on the UI task.
#[cfg_attr(test, track_caller)]
pub(crate) fn index() -> ModuleIndex {
    #[cfg(test)]
    crate::test_lock::assert_held("the module index");
    ModuleIndex::over(state::index_slots())
}

#[cfg(test)]
mod tests;
