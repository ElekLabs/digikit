use super::*;
use crate::package::loader::Block;
use crate::package::records::record_block::RecordBlock;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::module::ModuleEntry;
use dkrt_abi::state::BootRow;

/// A record for module `rec` in a host block that the test keeps in `mem`.
fn record(mem: &mut Vec<u64>, rec: usize) -> *mut ModuleRecord {
    let layout = RecordBlock::new(32, None);
    *mem = vec![0u64; (layout.bytes() as usize).div_ceil(8)];
    unsafe {
        let laid = layout.lay(Block {
            ptr: mem.as_mut_ptr() as *mut u8,
            addr: DevAddr::NULL,
        });
        ModuleRecord::init_at(laid.record, rec, 0x2000, layout, None);
        laid.record
    }
}

#[test]
fn an_enrolled_record_is_found_by_number_and_a_free_slot_is_not() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let mut slots = [core::ptr::null_mut(); REC_CEIL];
    let (mut index, mut mem) = (ModuleIndex::over(&mut slots), Vec::new());
    unsafe {
        let r = record(&mut mem, 2);
        assert!(index.get(2).is_none());
        index.enroll(2, r);
        assert_eq!(index.get(2).map(|r| r.rec()), Some(2));
        assert!(index.get(1).is_none());
        assert!(index.get(REC_CEIL).is_none(), "out of range");
    }
}

#[test]
fn a_released_record_is_gone_and_its_magic_is_cleared() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let mut slots = [core::ptr::null_mut(); REC_CEIL];
    let (mut index, mut mem) = (ModuleIndex::over(&mut slots), Vec::new());
    unsafe {
        let r = record(&mut mem, 0);
        index.enroll(0, r);
        assert!(index.release(0));
        assert!(index.get(0).is_none());
        assert!(!(*r).is_live(), "a stale pointer fails the magic check");
        assert!(!index.release(0), "a second release finds nothing");
    }
}

#[test]
fn enrolling_over_a_slot_replaces_the_record() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let mut slots = [core::ptr::null_mut(); REC_CEIL];
    let (mut index, mut a, mut b) = (ModuleIndex::over(&mut slots), Vec::new(), Vec::new());
    unsafe {
        let (old, new) = (record(&mut a, 1), record(&mut b, 1));
        index.enroll(1, old);
        index.enroll(1, new);
        assert_eq!(index.raw(1), new);
    }
}

#[test]
fn each_visits_the_enrolled_records_in_order() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let mut slots = [core::ptr::null_mut(); REC_CEIL];
    let (mut index, mut a, mut b) = (ModuleIndex::over(&mut slots), Vec::new(), Vec::new());
    unsafe {
        let (r5, r2) = (record(&mut a, 5), record(&mut b, 2));
        index.enroll(5, r5);
        index.enroll(2, r2);
        let mut seen = Vec::new();
        index.each(|r| seen.push(r.rec()));
        assert_eq!(seen, [2, 5]);
    }
}

#[test]
fn a_record_that_lost_its_magic_is_not_given_out() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let mut slots = [core::ptr::null_mut(); REC_CEIL];
    let (mut index, mut mem) = (ModuleIndex::over(&mut slots), Vec::new());
    unsafe {
        let r = record(&mut mem, 3);
        index.enroll(3, r);
        (*r).clear_magic();
        assert!(index.get(3).is_none());
        assert_eq!(index.raw(3), r, "the table check still sees it");
    }
}

/// An image-less record for module `rec` in a host block that the test keeps in `mem`.
fn imageless(mem: &mut Vec<u64>, rec: usize) -> *mut ModuleRecord {
    let layout = RecordBlock::imageless();
    *mem = vec![0u64; (layout.bytes() as usize).div_ceil(8)];
    unsafe {
        let laid = layout.lay(Block {
            ptr: mem.as_mut_ptr() as *mut u8,
            addr: DevAddr::NULL,
        });
        ModuleRecord::init_imageless(
            laid.record,
            rec,
            0x4000,
            layout,
            ModuleEntry::of_row(&BootRow::SELECTED),
        );
        laid.record
    }
}

#[test]
fn enrolling_over_an_image_less_record_gives_its_block_back_and_ends_it() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let mut slots = [core::ptr::null_mut(); REC_CEIL];
    let (mut index, mut a, mut b) = (ModuleIndex::over(&mut slots), Vec::new(), Vec::new());
    unsafe {
        let (old, new) = (imageless(&mut a, 1), record(&mut b, 1));
        assert_eq!(index.enroll(1, old), None, "an empty slot frees nothing");
        assert!(index.get(1).unwrap().is_imageless());
        assert_eq!(index.enroll(1, new), Some(0x4000));
        assert!(!(*old).is_live(), "the replaced record is ended");
        assert_eq!(index.raw(1), new);
        let mut c = Vec::new();
        assert_eq!(
            index.enroll(1, imageless(&mut c, 1)),
            None,
            "a record with an image is not handed back"
        );
    }
}
