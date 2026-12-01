use super::*;
use dkrt_abi::provider::name_hash;
use dkrt_tables::{Readers, Row, TableDesc};

const UNSHARED: &str = "machine_types";
const SHARED: &str = "key_subscribers";

fn desc(name: &str, rows: u16, shared: bool) -> TableDesc {
    TableDesc::new(
        name_hash(name),
        rows,
        0,
        Readers::UI,
        u8::from(shared), // DK_TABLE_SHARED is bit 0
        0,
        &[4],
    )
    .unwrap()
}

fn tables() -> PlatformTables<'static> {
    let rows = |n: u16| -> &'static mut [Row] {
        Box::leak(vec![Row::FREE; n as usize].into_boxed_slice())
    };
    PlatformTables::bind_all([
        (desc(UNSHARED, 8, false), rows(8)),
        (desc(SHARED, 4, true), rows(4)),
    ])
    .unwrap()
}

fn pool(name: &str, ledger: &ResourceLedger) -> (u32, u32) {
    let r = ledger
        .pool_report(TablePools::key(name_hash(name)))
        .unwrap();
    (r.limit(), r.used())
}

#[test]
fn each_table_is_a_core_pool_of_its_capacity() {
    let mut l = ResourceLedger::new();
    TablePools::declare(&mut l, &tables()).unwrap();
    assert_eq!(pool(UNSHARED, &l), (8, 0));
    assert_eq!(pool(SHARED, &l), (4, 0));
    assert_eq!(
        TablePools::declare(&mut l, &tables()),
        Err(LedgerError::Duplicate)
    );
}

#[test]
fn a_second_holder_of_a_table_is_refused_naming_the_first() {
    let mut l = ResourceLedger::new();
    TablePools::declare(&mut l, &tables()).unwrap();
    TablePools::hold(&mut l, OwnerId(3), name_hash(UNSHARED), None).unwrap();
    assert_eq!(pool(UNSHARED, &l), (8, 8));
    let Err(ClaimError::Short(short)) =
        TablePools::hold(&mut l, OwnerId(4), name_hash(UNSHARED), None)
    else {
        panic!("a second holder is refused")
    };
    assert_eq!(short.holder(), Some(OwnerId(3)));
    assert_eq!(short.pool(), TablePools::key(name_hash(UNSHARED)));
    // the holder gone, the table is free for the other
    l.release(OwnerId(3));
    TablePools::hold(&mut l, OwnerId(4), name_hash(UNSHARED), None).unwrap();
}

#[test]
fn services_share_the_rows_of_a_shared_table_until_it_is_full() {
    let mut l = ResourceLedger::new();
    TablePools::declare(&mut l, &tables()).unwrap();
    let t = name_hash(SHARED);
    TablePools::hold(&mut l, OwnerId(3), t, Some(3)).unwrap();
    TablePools::hold(&mut l, OwnerId(4), t, Some(1)).unwrap();
    assert!(TablePools::hold(&mut l, OwnerId(5), t, Some(1)).is_err());
    assert_eq!(pool(SHARED, &l), (4, 4));
}

#[test]
fn a_table_that_is_not_in_the_image_has_no_pool_to_hold() {
    let mut l = ResourceLedger::new();
    TablePools::declare(&mut l, &tables()).unwrap();
    assert!(matches!(
        TablePools::hold(&mut l, OwnerId(3), name_hash("nothing"), Some(1)),
        Err(ClaimError::Short(_))
    ));
}

#[test]
fn retain_with_no_stuck_row_changes_nothing() {
    let mut l = ResourceLedger::new();
    let t = tables();
    TablePools::declare(&mut l, &t).unwrap();
    TablePools::retain(&mut l, &t);
    assert_eq!(pool(UNSHARED, &l), (8, 0));
}
