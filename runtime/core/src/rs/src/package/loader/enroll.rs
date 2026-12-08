//! The block of a module file and its record: how many bytes the arena is asked for, and the placement of the `ModuleRecord` (and the settings part) at the tail of the block.
//! Plain functions over the checked file: the generic loader only calls them.
use super::*;
use crate::package::records::{ModuleRecord, RecordBlock};
use dkrt_abi::module::ModuleEntry;

/// Does the checked module file import the register call of Workbench settings (`dkheader::imports_ui`)? Its block then holds the settings part.
unsafe fn registers_ui(c: &Checked) -> bool {
    let image::Head {
        import_off,
        import_n,
        ..
    } = c.head;
    let mut i = 0;
    while i < import_n as usize {
        let p =
            c.f.add(import_off as usize + i * dkheader::CF_IMPORT_LEN as usize);
        let n = cstr_len(p, dkheader::CF_IMPORT_LEN as usize);
        if dkheader::imports_ui(core::slice::from_raw_parts(p, n)) {
            return true;
        }
        i += 1;
    }
    false
}

/// The layout of the block of the module file `c`: image, bss and the tail.
pub(super) unsafe fn record_block(c: &Checked) -> RecordBlock {
    let image::Head {
        image_size, bss, ..
    } = c.head;
    RecordBlock::new(
        image_size + bss,
        registers_ui(c).then_some(crate::package::module_ui::PART),
    )
}

/// The bytes the arena is asked for to place `c` as record `rec`: a module's block holds its record behind the image and bss, a service file's is the image and bss.
pub(super) unsafe fn block_bytes(rec: usize, c: &Checked) -> u32 {
    if rec < PROVIDER_BASE {
        record_block(c).bytes()
    } else {
        let image::Head {
            image_size, bss, ..
        } = c.head;
        image_size + bss
    }
}

/// Write module `rec`'s record into its block `blk`, not yet published: the entry starts INIT with the row of the image-less record that holds the slot, if one does (its name and
/// path hash stay with the module's index). The loader fills the entry, then `publish_record` makes it the module's.
pub(super) unsafe fn lay_record(rec: usize, c: &Checked, blk: Block) -> *mut ModuleRecord {
    let layout = record_block(c);
    let laid = layout.lay(blk);
    let prior = records::index()
        .get(rec)
        .filter(|old| old.is_imageless())
        .map(|old| *old.entry().row());
    ModuleRecord::init_at(laid.record, rec, blk.addr.get(), layout, prior);
    if !laid.ui.is_null() {
        crate::package::module_ui::format_part(laid.ui);
    }
    laid.record
}

/// Publish the record `lay_record` wrote in the index, the last store of a placement. An image-less record that held the slot is replaced; its block address is returned for
/// the caller to free, after the new block is in place.
pub(super) unsafe fn publish_record(rec: usize, record: *mut ModuleRecord) -> Option<u32> {
    records::index().enroll(rec, record)
}

/// Write the image-less record of module `rec` into its block `blk`, over `entry`, and publish it. The slot holds no record (the caller checked).
pub(super) unsafe fn enroll_imageless(rec: usize, entry: ModuleEntry, blk: Block) {
    let layout = RecordBlock::imageless();
    let laid = layout.lay(blk);
    ModuleRecord::init_imageless(laid.record, rec, blk.addr.get(), layout, entry);
    records::index().enroll(rec, laid.record);
}
