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

/// The name formatter of the MOD page runs in the UI task, also inside a part call: it reads the static tables and does not enter the owner. No shape is loaded for wave 7, so it names
/// nothing (the suite's hook case shows only that the entry runs and the owner is not entered).
#[test]
fn an_lfo_page_hook_fired_inside_a_part_call_never_enters_the_owner() {
    use dkrt_test_support::hook_context::HookContext;
    file::dk_svc_start().expect("start");
    let hold = |f: &mut dyn FnMut()| {
        DK_SVC_OWNER.run((), |_| f());
    };
    let refused = || DK_SVC_OWNER.refused();
    let mut buf = [0u8; 8];
    let fired = HookContext::InPartCall.fire(&hold, &refused, &mut || unsafe {
        file::hooks::dk_lfo_name(7 << 8, buf.as_mut_ptr(), 7)
    });
    file::dk_svc_stop();
    assert_eq!(fired.result, 0, "no shape is loaded for wave 7");
    assert_eq!(fired.refused, 0, "the hook did not enter the owner");
}
