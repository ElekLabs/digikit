//! The record of a module that is not loaded: a selected module that was unloaded, failed or was refused keeps its entry in a small image-less record, so the story of the module
//! outlives the load or the block that ended it.
use super::*;
use crate::package::records::RecordBlock;
use dkrt_abi::module::ModuleEntry;
use dkrt_abi::state::BootRow;

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// Keep `row` for module `rec`. A module that has a record already (it loaded, or an earlier pass kept one) has its row set to it; else the row goes in a new image-less
    /// record (`keep_entry`).
    pub(crate) unsafe fn keep_row(&mut self, rec: usize, row: &BootRow) -> i32 {
        if rec >= REC_CEIL {
            return OK;
        }
        if let Some(record) = records::index().get(rec) {
            record.entry_mut().set_row(row);
            return OK;
        }
        self.keep_entry(rec, ModuleEntry::of_row(row))
    }

    /// Module `rec`'s block is gone (`free_block`): its demoted entry stays in an image-less record (an ACTIVE row is UNLOADED now), and the loaded count drops with it. A
    /// module that is torn down while it is still INIT never finished loading: its row is the load's to report (the boot's pass, or `RealOps::load` for a live job), so no record is
    /// kept for it here.
    pub(super) unsafe fn keep_unloaded(&mut self, rec: usize, gone: &ModuleEntry) {
        if gone.row().state() == dkrt_sdk::STATE_INIT {
            return;
        }
        if gone.row().state() == dkrt_sdk::STATE_ACTIVE {
            let b = crate::package::resident::boot::info();
            if b.loaded > 0 {
                b.loaded -= 1;
            }
        }
        let _ = self.keep_entry(rec, gone.demoted());
    }

    /// An image-less record over `entry` for module `rec`, one small block from the top of the arena (`RecordBlock::imageless`). `E_NOMEM` when the arena has no room: the index
    /// shows FAILED with that code (`LoadsView`) and the load status of the row is only in the log.
    unsafe fn keep_entry(&mut self, rec: usize, entry: ModuleEntry) -> i32 {
        match self.m.alloc_tail(RecordBlock::imageless().bytes()) {
            Some(blk) => {
                enroll::enroll_imageless(rec, entry, blk);
                OK
            }
            None => E_NOMEM,
        }
    }
}

/// `Loader::keep_row` of the device's loader.
pub unsafe fn keep_row(rec: usize, row: &BootRow) -> i32 {
    loader().keep_row(rec, row)
}
