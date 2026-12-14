//! The record of one loaded module, at the tail of the module's arena block (`RecordBlock`): the resident core's `ModuleEntry` first (the module, its path, its boot row, its menu),
//! then the package's own state. It lives and dies with the block: what must outlive the block (the selection index, a processor job that is still retiring, what a refused
//! package left for the boot report) stays in the loader and the session.

use super::record_block::RecordBlock;
use dkrt_abi::module::{ModuleEntry, ENTRY_BYTES};
use dkrt_abi::state::BootRow;

/// One module's record. `repr(C)`: the entry is first (its magic is the record's: `DKRT_INDEX` points at the record as at an entry), then the package's fields in this order,
/// with the one `flags` byte, so the ColdFire size is the sum of its fields (`RECORD_BYTES`).
#[repr(C)]
pub(crate) struct ModuleRecord {
    entry: ModuleEntry,
    /// The block of the module's committed records (`attach` applies it), or null; kept from the commit to the take-down.
    reg: *const u8,
    reg_size: u32,
    /// The device address of the block, which is the module's base, and the bytes asked of the arena.
    block: u32,
    block_bytes: u32,
    /// Offset of the settings part from this record (0: the module has none).
    ui_at: u16,
    /// The module record number this record belongs to.
    rec: u8,
    /// `IMAGELESS`: the block holds no module, only this record: its entry's row says what became of the module.
    flags: u8,
}

/// The `flags` bit of a record that has no image: the module at its number is not loaded (`ModuleRecord::init_imageless`).
const IMAGELESS: u8 = 1;

// The ColdFire size is the sum of the fields (no hidden padding) and the number the host fit counts with; the host's pointers are wider.
#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(core::mem::size_of::<ModuleRecord>() == dkheader::RECORD_BYTES as usize);
    assert!(core::mem::size_of::<ModuleRecord>() == ENTRY_BYTES + 4 + 4 + 4 + 4 + 2 + 1 + 1);
    assert!(core::mem::align_of::<ModuleRecord>() == dkheader::RECORD_ALIGN as usize);
};

impl ModuleRecord {
    /// The bytes of an image-less block (`RecordBlock::imageless`): the record alone.
    pub(super) const IMAGELESS_BYTES: u32 = core::mem::size_of::<ModuleRecord>() as u32;

    /// Write a record for module `rec` at `at`, in a block at device address `block` laid out as `layout`. The entry starts INIT with the row of the record it replaces
    /// (`prior`: an image-less record's name and path hash stay with the slot). Nothing publishes it: `ModuleIndex::enroll` does, last.
    ///
    /// # Safety
    /// `at` is valid for a write of a record, as `RecordBlock::lay` gives it.
    pub(crate) unsafe fn init_at(
        at: *mut ModuleRecord,
        rec: usize,
        block: u32,
        layout: RecordBlock,
        prior: Option<BootRow>,
    ) {
        let mut entry = ModuleEntry::new();
        if let Some(row) = prior {
            entry.set_row(&row);
        }
        entry.row_mut().restart();
        at.write(ModuleRecord {
            entry,
            reg: core::ptr::null(),
            reg_size: 0,
            block,
            block_bytes: layout.bytes(),
            ui_at: layout.ui_from_record(),
            rec: rec as u8,
            flags: 0,
        });
    }

    /// Write the image-less record of module `rec` at `at` (a block laid out by `RecordBlock::imageless`) over `entry`, the entry of the module that is not loaded. Nothing
    /// publishes it: `ModuleIndex::enroll` does.
    ///
    /// # Safety
    /// `at` is valid for a write of `ModuleRecord::IMAGELESS_BYTES`, as `RecordBlock::lay` gives it.
    pub(crate) unsafe fn init_imageless(
        at: *mut ModuleRecord,
        rec: usize,
        block: u32,
        layout: RecordBlock,
        entry: ModuleEntry,
    ) {
        at.write(ModuleRecord {
            entry,
            reg: core::ptr::null(),
            reg_size: 0,
            block,
            block_bytes: layout.bytes(),
            ui_at: 0,
            rec: rec as u8,
            flags: IMAGELESS,
        });
    }

    /// The resident core's part of the record.
    pub(crate) fn entry(&self) -> &ModuleEntry {
        &self.entry
    }

    pub(crate) fn entry_mut(&mut self) -> &mut ModuleEntry {
        &mut self.entry
    }

    /// Is this the record of a module that is not loaded (it has no image behind it)?
    pub(crate) fn is_imageless(&self) -> bool {
        self.flags & IMAGELESS != 0
    }

    /// Does the record hold its magic (it has not been released or overwritten)?
    pub(crate) fn is_live(&self) -> bool {
        self.entry.is_live()
    }

    /// Cleared at release: a stale pointer to the record fails `is_live`.
    pub(super) fn clear_magic(&mut self) {
        self.entry.clear_magic();
    }

    pub(crate) fn rec(&self) -> usize {
        self.rec as usize
    }

    pub(crate) fn block(&self) -> u32 {
        self.block
    }

    pub(crate) fn block_bytes(&self) -> u32 {
        self.block_bytes
    }

    /// The module's committed records, as (block, size): size 0 when it has none.
    pub(crate) fn reg(&self) -> (*const u8, u32) {
        (self.reg, self.reg_size)
    }

    pub(crate) fn set_reg(&mut self, block: *const u8, size: u32) {
        self.reg = block;
        self.reg_size = size;
    }

    pub(crate) fn clear_reg(&mut self) {
        self.set_reg(core::ptr::null(), 0);
    }

    /// Test only: a record for module `rec` that nothing frees, with no settings part (the host tests have no arena block to lay one in). The index holds records, so a
    /// test that fills it with a bare `ModuleEntry` has the package's reads of the record's own fields run past the entry.
    #[cfg(test)]
    pub(crate) fn leaked_for_test(rec: usize) -> &'static mut ModuleRecord {
        let mut r = std::boxed::Box::new(unsafe { core::mem::zeroed::<ModuleRecord>() });
        r.entry = ModuleEntry::new();
        r.rec = rec as u8;
        std::boxed::Box::leak(r)
    }

    /// The settings part behind the record, or null when the block has none.
    pub(crate) fn ui_part(&mut self) -> *mut u8 {
        if self.ui_at == 0 {
            core::ptr::null_mut()
        } else {
            unsafe { (self as *mut ModuleRecord as *mut u8).add(self.ui_at as usize) }
        }
    }
}

#[cfg(test)]
mod tests;
