//! The service file (`dks/src/lib.rs`): its row reaches the object only through the owner guard.
use dkrt_abi::provider::{check, PartLookup, PART_RECORDS, RECORDS_NEWEST};
use dkrt_service_suite as _;

// the service file's source: its `service!` call is the one place that lists the parts
// this file only looks at the row: the hooks of the file are the suite's (`fixture.rs`)
#[allow(dead_code)]
#[path = "../dks/src/lib.rs"]
mod file;
pub use file::DK_SVC_OWNER;

/// The file adopts the records part (the shapes reach the table only through it).
#[test]
fn the_file_adopts_the_records_part() {
    // SAFETY: the row is a static of this binary
    let row = unsafe { check(file::dk_svc_row(), 0..usize::MAX) }.expect("a valid row");
    assert!(matches!(
        row.part(PART_RECORDS, RECORDS_NEWEST),
        PartLookup::Found { .. }
    ));
}

#[test]
fn the_row_reaches_the_object_through_the_owner_guard() {
    file::dk_svc_start().expect("start");
    dkrt_test_support::contract::row_is_guarded(
        file::dk_svc_row(),
        &|f| {
            DK_SVC_OWNER.run((), |_| f());
        },
        &|| DK_SVC_OWNER.refused(),
    );
    file::dk_svc_stop();
}
