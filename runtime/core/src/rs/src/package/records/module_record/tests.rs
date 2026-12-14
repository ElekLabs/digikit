use super::*;
use crate::package::loader::Block;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::module::ModuleEntry;
use dkrt_sdk::{E_IMPORT, E_INIT};

impl ModuleRecord {
    /// A record for module `rec` that nothing frees, with no settings part (the host tests have no arena block to lay one in). The index holds records, so a
    /// test that fills it with a bare `ModuleEntry` has the package's reads of the record's own fields run past the entry.
    pub(crate) fn leaked_for_test(rec: usize) -> &'static mut ModuleRecord {
        let mut r = std::boxed::Box::new(unsafe { core::mem::zeroed::<ModuleRecord>() });
        r.entry = ModuleEntry::new();
        r.rec = rec as u8;
        std::boxed::Box::leak(r)
    }
}

fn record_in(mem: &mut Vec<u64>, layout: RecordBlock) -> *mut ModuleRecord {
    *mem = vec![0u64; (layout.bytes() as usize).div_ceil(8)];
    let blk = Block {
        ptr: mem.as_mut_ptr() as *mut u8,
        addr: DevAddr::NULL,
    };
    unsafe {
        let laid = layout.lay(blk);
        ModuleRecord::init_at(laid.record, 3, 0x1000, layout, None);
        laid.record
    }
}

#[test]
fn a_new_record_is_live_and_names_its_block_and_number() {
    let layout = RecordBlock::new(64, None);
    let mut mem = Vec::new();
    let r = unsafe { &mut *record_in(&mut mem, layout) };
    assert!(r.is_live());
    assert_eq!(
        (r.rec(), r.block(), r.block_bytes()),
        (3, 0x1000, layout.bytes())
    );
    assert_eq!(r.reg().1, 0);
    assert!(r.ui_part().is_null());
}

#[test]
fn a_record_gives_back_the_records_block_that_was_set_and_clears_it() {
    let mut mem = Vec::new();
    let r = unsafe { &mut *record_in(&mut mem, RecordBlock::new(64, None)) };
    let bytes = [0u8; 4];
    r.set_reg(bytes.as_ptr(), 4);
    assert_eq!(r.reg(), (bytes.as_ptr(), 4));
    r.clear_reg();
    assert_eq!(r.reg(), (core::ptr::null(), 0));
}

#[test]
fn the_settings_part_lies_behind_the_record_when_the_block_has_one() {
    let layout = RecordBlock::new(64, Some((100, 2)));
    let mut mem = Vec::new();
    let r = unsafe { &mut *record_in(&mut mem, layout) };
    let (rec_at, part) = (r as *mut ModuleRecord as usize, r.ui_part() as usize);
    assert_eq!(part - rec_at, layout.ui_from_record() as usize);
}

#[test]
fn clearing_the_magic_ends_the_record() {
    let mut mem = Vec::new();
    let r = unsafe { &mut *record_in(&mut mem, RecordBlock::new(64, None)) };
    r.clear_magic();
    assert!(!r.is_live());
}

#[test]
fn an_image_less_record_names_its_block_and_holds_the_row_of_the_module() {
    let layout = RecordBlock::imageless();
    let mut mem = vec![0u64; (layout.bytes() as usize).div_ceil(8)];
    let mut row = BootRow::SELECTED;
    row.set_result(E_IMPORT);
    row.set_needs(&[3; 12]);
    row.set_name(b"gone.dkm");
    row.set_boot_path(0xfeed);
    let r = unsafe {
        let laid = layout.lay(Block {
            ptr: mem.as_mut_ptr() as *mut u8,
            addr: DevAddr::NULL,
        });
        ModuleRecord::init_imageless(laid.record, 4, 0x3000, layout, ModuleEntry::of_row(&row));
        &mut *laid.record
    };
    assert!(r.is_live() && r.is_imageless());
    assert_eq!(
        (r.rec(), r.block(), r.block_bytes()),
        (4, 0x3000, layout.bytes())
    );
    assert_eq!(r.entry().row(), &row);
    assert_eq!(r.entry().module().used, 0, "no module is loaded");
    assert!(r.ui_part().is_null());
    assert_eq!(r.reg().1, 0);
    assert_eq!(
        layout.bytes(),
        dkheader::record_tail(0, core::mem::size_of::<ModuleRecord>() as u32, 0, 2).bytes
    );
}

#[test]
fn a_record_with_an_image_is_not_image_less_and_starts_at_init() {
    let mut mem = Vec::new();
    let r = unsafe { &mut *record_in(&mut mem, RecordBlock::new(64, None)) };
    assert!(!r.is_imageless());
    assert_eq!(r.entry().row().state(), dkrt_sdk::STATE_INIT);
}

#[test]
fn a_record_that_replaces_an_image_less_one_keeps_its_name_and_path_hash() {
    let layout = RecordBlock::new(64, None);
    let mut mem = vec![0u64; (layout.bytes() as usize).div_ceil(8)];
    let mut prior = BootRow::SELECTED;
    prior.set_name(b"a.dkm");
    prior.set_boot_path(0xabcd);
    prior.set_result(E_INIT);
    let r = unsafe {
        let laid = layout.lay(Block {
            ptr: mem.as_mut_ptr() as *mut u8,
            addr: DevAddr::NULL,
        });
        ModuleRecord::init_at(laid.record, 1, 0x1000, layout, Some(prior));
        &mut *laid.record
    };
    let row = r.entry().row();
    assert_eq!(
        (&row.name()[..6], row.boot_path()),
        (&b"a.dkm\0"[..], 0xabcd)
    );
    assert_eq!(
        (row.state(), row.result()),
        (dkrt_sdk::STATE_INIT, dkrt_sdk::OK),
        "the last attempt is over"
    );
}
