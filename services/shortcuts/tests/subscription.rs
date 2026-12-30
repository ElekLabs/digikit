//! The service's row of the shared table `key_subscribers` (`core/input`), over the fake table of `FakeCore`: it takes one row when it starts and holds the address of the key
//! routine; the table clears that row when the service stops; a start refuses when the image has no table or no row is left.
mod support;

use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::{name_hash, Provider};
use dkrt_sdk::{E_EXISTS, E_MISSING, E_TABLE_FULL};
use dkrt_svc_shortcuts::subscription::TABLE;
use dkrt_test_support::{start_boxed, FakeCore, Quiet, SERVICE_PACKAGE};
use support::{core_with_table, Owner, FIRST, ROUTINE, ROWS};

/// The row the service holds, as the bytes of its one column.
fn column(core: &FakeCore, at: u16) -> Vec<u8> {
    let t = core.tables();
    let d = *t.tables().table(name_hash(TABLE)).unwrap().desc();
    t.writer().column(&d, at - FIRST, 0)
}

#[test]
fn the_service_takes_one_row_with_the_routine_address_when_it_starts() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let _s = start_boxed::<Owner>(&core).expect("the start");
    let report = core.tables().tables().report().next().unwrap();
    // a held row: the service's, with no consumer
    assert_eq!((report.held, report.leased, report.capacity), (1, 0, ROWS));
    assert_eq!(column(&core, FIRST), ROUTINE.to_be_bytes());
}

#[test]
fn the_table_clears_the_row_when_the_service_stops_and_the_service_writes_no_vacant_value() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    let mut s = start_boxed::<Owner>(&core).unwrap();
    // `stop` of the service changes no row: the table does it
    Provider::stop(&mut *s, &core);
    assert_eq!(column(&core, FIRST), ROUTINE.to_be_bytes());
    assert_eq!(core.tables().vacate(SERVICE_PACKAGE, true), 1);
    assert_eq!(core.tables().quiet(SERVICE_PACKAGE), Quiet::Yes);
    assert_eq!(column(&core, FIRST), [0; 4], "null: the walker skips it");
}

#[test]
fn an_image_without_the_table_refuses_the_start() {
    let _g = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    assert_eq!(start_boxed::<Owner>(&core).err(), Some(E_MISSING));
}

/// A second service of the shared table (`OTHER`) holds `n` rows under keys of its own.
fn other_service_holds(core: &FakeCore, n: u32) {
    core.tables().begin_start(PackageId(SERVICE_PACKAGE.0 + 1));
    let h = core.table(name_hash(TABLE));
    for k in 0..n {
        assert!(core.table_hold_free(h as u32, 100 + k, &[0, 0, 0, 1]) >= 0);
    }
    core.tables().end_start();
}

#[test]
fn a_shared_table_admits_the_service_while_a_row_is_left_and_a_second_copy_is_refused() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    other_service_holds(&core, ROWS as u32 - 1);
    let _first = start_boxed::<Owner>(&core).expect("the last row");
    assert_eq!(
        start_boxed::<Owner>(&core).err(),
        Some(E_EXISTS),
        "same key"
    );
}

#[test]
fn a_table_with_no_row_left_refuses_the_start() {
    let _g = dkrt_test_support::contract::locked();
    let core = core_with_table();
    other_service_holds(&core, ROWS as u32);
    assert_eq!(start_boxed::<Owner>(&core).err(), Some(E_TABLE_FULL));
}
