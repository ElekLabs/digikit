//! The service file (`dks/src/lib.rs`): its row reaches the object only through the owner guard.
use dkrt_service_suite as _;

// the service file's source: its `service!` call is the one place that lists the parts
// this file only looks at the row: the hooks of the file are the suite's (`fixture.rs`)
#[allow(dead_code)]
#[path = "../dks/src/lib.rs"]
mod file;
pub use file::DK_SVC_OWNER;

#[test]
fn the_row_reaches_the_object_through_the_owner_guard() {
    let _g = dkrt_test_support::contract::locked();
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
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
