use super::*;
use crate::package::loader::Block;
use dkrt_abi::dev_addr::DevAddr;

fn record_in(mem: &mut Vec<u64>, layout: RecordBlock) -> *mut ModuleRecord {
    *mem = vec![0u64; (layout.bytes() as usize).div_ceil(8)];
    let blk = Block {
        ptr: mem.as_mut_ptr() as *mut u8,
        addr: DevAddr::NULL,
    };
    unsafe {
        let laid = layout.lay(blk);
        ModuleRecord::init_at(laid.record, 3, 0x1000, layout);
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
fn an_image_less_record_names_its_block_and_holds_what_the_refusal_left() {
    let layout = RecordBlock::imageless();
    let mut mem = vec![0u64; (layout.bytes() as usize).div_ceil(8)];
    let refusal = Refusal::new(-7, None, [3; 12]);
    let r = unsafe {
        let laid = layout.lay(Block {
            ptr: mem.as_mut_ptr() as *mut u8,
            addr: DevAddr::NULL,
        });
        ModuleRecord::init_imageless(laid.record, 4, 0x3000, layout, refusal);
        &mut *laid.record
    };
    assert!(r.is_live() && r.is_imageless());
    assert_eq!(
        (r.rec(), r.block(), r.block_bytes()),
        (4, 0x3000, layout.bytes())
    );
    assert_eq!(r.refusal(), Some(&refusal));
    assert!(r.ui_part().is_null());
    assert_eq!(r.reg().1, 0);
    assert!(layout.bytes() > core::mem::size_of::<ModuleRecord>() as u32);
}

#[test]
fn a_record_with_an_image_has_no_refusal() {
    let mut mem = Vec::new();
    let r = unsafe { &mut *record_in(&mut mem, RecordBlock::new(64, None)) };
    assert!(!r.is_imageless() && r.refusal().is_none());
}
