use super::*;
use dkrt_abi::dev_addr::DevAddr;

const PART: (usize, usize) = (100, 2);
const RECORD: u32 = core::mem::size_of::<ModuleRecord>() as u32;

/// A zeroed host block of `b.bytes()` bytes, 8-aligned like an arena block.
fn host_block(mem: &mut Vec<u64>, b: RecordBlock) -> Block {
    *mem = vec![0u64; (b.bytes() as usize).div_ceil(8)];
    Block {
        ptr: mem.as_mut_ptr() as *mut u8,
        addr: DevAddr::NULL,
    }
}

#[test]
fn a_block_without_a_part_is_the_image_and_the_record() {
    let b = RecordBlock::new(64, None);
    assert!(!b.has_ui());
    assert_eq!(b.ui_from_record(), 0);
    assert_eq!(b.bytes(), 64 + RECORD);
    assert_eq!(b.image_bytes(), 64);
}

#[test]
fn the_part_follows_the_record_and_the_block_grows_by_it() {
    let (plain, with) = (RecordBlock::new(64, None), RecordBlock::new(64, Some(PART)));
    assert!(with.has_ui());
    assert_eq!(with.bytes(), plain.bytes() + PART.0 as u32);
    assert_eq!(with.ui_from_record() as u32, RECORD);
}

#[test]
fn the_record_starts_aligned_even_behind_an_odd_bss() {
    let b = RecordBlock::new(65, Some(PART));
    let mut mem = Vec::new();
    let blk = host_block(&mut mem, b);
    let laid = unsafe { b.lay(blk) };
    let at = laid.record as usize - blk.ptr as usize;
    assert!(at >= 65 && at % core::mem::align_of::<ModuleRecord>() == 0);
    assert_eq!(
        laid.ui as usize - laid.record as usize,
        b.ui_from_record() as usize
    );
    assert!(laid.ui as usize + PART.0 <= blk.ptr as usize + b.bytes() as usize);
}

#[test]
fn a_block_without_a_part_lays_no_part() {
    let b = RecordBlock::new(32, None);
    let mut mem = Vec::new();
    let blk = host_block(&mut mem, b);
    assert!(unsafe { b.lay(blk) }.ui.is_null());
}
