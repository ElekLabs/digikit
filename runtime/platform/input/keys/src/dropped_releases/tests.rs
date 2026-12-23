//! The store of dropped releases over a host: the slots, the full case, the reuse after a take.

use super::{Dropped, DroppedReleases, DROPPED_SLOTS, DROPPED_TYPE};
use core::ffi::c_void;

fn kind(record: *const c_void) -> u8 {
    unsafe { record.cast::<u8>().read() }
}

fn post(store: &DroppedReleases, code: u32) -> *const c_void {
    store.post(code, 0x12, 77).expect("a free slot")
}

#[test]
fn a_posted_record_has_the_dropped_type_and_a_take_gives_its_key() {
    let store = DroppedReleases::new();
    let record = post(&store, 9);
    assert_eq!(kind(record), DROPPED_TYPE);
    assert_eq!(
        store.take(record),
        Some(Dropped {
            code: 9,
            flags: 0x12
        })
    );
}

#[test]
fn the_record_carries_the_code_flags_and_time_where_a_key_record_has_them() {
    let store = DroppedReleases::new();
    let record = post(&store, 0x2b).cast::<u32>();
    let words = unsafe {
        [
            record.add(1).read(),
            record.add(2).read(),
            record.add(3).read(),
        ]
    };
    assert_eq!(words, [0x2b, 0x12, 77]);
}

#[test]
fn a_taken_record_is_taken_once() {
    let store = DroppedReleases::new();
    let record = post(&store, 1);
    assert!(store.take(record).is_some());
    assert_eq!(store.take(record), None);
    assert_eq!(store.delivered(), 1);
}

#[test]
fn a_pointer_that_is_not_a_slot_is_ignored() {
    let store = DroppedReleases::new();
    let record = post(&store, 1);
    let other = [0u32; 4];
    assert_eq!(store.take((&raw const other).cast()), None);
    let inside = record.cast::<u8>().wrapping_add(4).cast::<c_void>();
    assert_eq!(store.take(inside), None);
    assert_eq!(store.pending(), 1);
}

#[test]
fn every_slot_is_used_before_a_release_is_lost() {
    let store = DroppedReleases::new();
    let records: Vec<_> = (0..DROPPED_SLOTS as u32).map(|n| post(&store, n)).collect();
    assert_eq!(store.pending(), DROPPED_SLOTS);
    assert_eq!(store.post(99, 0, 0), None);
    assert_eq!(store.lost(), 1);
    // the records already held are untouched by the refused post
    for (n, record) in records.into_iter().enumerate() {
        assert_eq!(store.take(record).map(|d| d.code), Some(n as u32));
    }
}

#[test]
fn a_slot_is_reused_only_after_its_take() {
    let store = DroppedReleases::new();
    let records: Vec<_> = (0..DROPPED_SLOTS as u32).map(|n| post(&store, n)).collect();
    assert_eq!(store.post(50, 0, 0), None);
    store.take(records[3]);
    let again = store.post(51, 0, 0).expect("the freed slot");
    assert_eq!(again, records[3]);
    assert_eq!(store.take(again).map(|d| d.code), Some(51));
    assert_eq!(store.lost(), 1);
}

#[test]
fn records_wait_in_slots_that_do_not_overlap() {
    let store = DroppedReleases::new();
    let a = post(&store, 1);
    let b = post(&store, 2);
    assert_ne!(a, b);
    assert_eq!(store.take(b).map(|d| d.code), Some(2));
    assert_eq!(store.take(a).map(|d| d.code), Some(1));
}

#[test]
fn a_full_store_reports_its_first_loss_once_and_keeps_counting() {
    let store = DroppedReleases::new();
    for code in 0..DROPPED_SLOTS as u32 {
        post(&store, code);
    }
    assert_eq!(
        store.first_loss(),
        None,
        "nothing is lost while a slot is free"
    );
    assert!(store.post(99, 0, 0).is_none());
    assert_eq!(store.first_loss(), Some(1));
    assert!(store.post(100, 0, 0).is_none());
    assert_eq!(
        store.first_loss(),
        None,
        "later losses are not reported again"
    );
    assert_eq!(store.lost(), 2);
}
