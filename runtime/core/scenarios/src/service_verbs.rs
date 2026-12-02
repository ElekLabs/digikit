//! The service-facing verbs: `CoreApi::table*` over `FakeCore`, which runs the real `ServiceTables` over `FakeRows`. What a service sees: a handle only inside `start_in`, the
//! statuses of a refusal, the owner a handle writes, and the lifecycle's taking verbs on the same tables.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_sdk::{E_BUSY, E_CONTEXT, E_EXISTS, E_MISSING, E_NOT_FOUND, E_RANGE, E_TABLE_FULL};
use dkrt_tables::{Quiet, Readers, TableDesc};
use dkrt_test_support::FakeCore;

const FIRST: u16 = 7;
const NAME: u32 = 0x7461_626c;
const ROWS: u16 = 4;
const OWNER: PackageId = PackageId(1);
const A: PackageId = PackageId(2);
const GRACE: u8 = 3;

/// A row whose pointer word is `word` and whose other column is `tag`.
fn row(word: u32, tag: u8) -> [u8; 6] {
    let b = word.to_be_bytes();
    [b[0], b[1], b[2], b[3], tag, tag]
}

/// A core with the test table, and the handle of the service `OWNER` that opened it in its start.
fn core_with_table(readers: u8) -> (FakeCore, u32) {
    let grace = if readers & Readers::TASK != 0 {
        GRACE
    } else {
        0
    };
    let core = FakeCore::new();
    core.set_tables(
        &[TableDesc::new(NAME, ROWS, FIRST, readers, 0, grace, &[4, 2]).unwrap()],
        0xee,
    );
    core.tables().begin_start(OWNER);
    let h = core.table(NAME);
    core.tables().end_start();
    assert!(h >= 0, "open: {h}");
    (core, h as u32)
}

#[test]
fn a_handle_is_issued_only_inside_start_and_only_for_a_table_of_the_image() {
    let core = FakeCore::new();
    core.set_tables(
        &[TableDesc::new(NAME, ROWS, FIRST, Readers::UI, 0, 0, &[4, 2]).unwrap()],
        0xee,
    );
    assert_eq!(core.table(NAME), E_CONTEXT);
    core.tables().begin_start(OWNER);
    assert_eq!(core.table(NAME ^ 1), E_MISSING);
    assert!(core.table(NAME) >= 0);
    core.tables().end_start();
    assert_eq!(core.table(NAME), E_CONTEXT);
    // a handle the core never gave names no table
    assert_eq!(core.table_row(0x00ff, 1), E_CONTEXT);
}

#[test]
fn the_verbs_answer_row_numbers_and_the_statuses_of_a_refusal() {
    let (core, h) = core_with_table(Readers::UI);
    let a = A.0 + 1;
    assert_eq!(core.table_add(h, a, 10, &row(0x1000, 1)), FIRST as i32);
    assert_eq!(core.table_add(h, a, 10, &row(0x1000, 1)), E_EXISTS);
    assert_eq!(
        core.table_add_at(h, FIRST as u32, a, 11, &row(0, 0)),
        E_BUSY
    );
    assert_eq!(core.table_add_at(h, 1, a, 11, &row(0, 0)), E_RANGE);
    assert_eq!(core.table_add(h, 0, 12, &row(0, 0)), E_RANGE);
    assert_eq!(core.table_row(h, 10), FIRST as i32);
    assert_eq!(core.table_row(h, 99), E_NOT_FOUND);
    assert_eq!(core.table_consumer(h, FIRST as u32), a);
    for k in 1..ROWS as u32 {
        assert!(core.table_add(h, a, 20 + k, &row(0x2000, k as u8)) >= 0);
    }
    assert_eq!(core.table_add(h, a, 99, &row(0, 0)), E_TABLE_FULL);
    let info = core.table_info(h).unwrap();
    assert_eq!(
        (
            info.capacity,
            info.first,
            info.leased,
            info.held,
            info.columns
        ),
        (ROWS, FIRST, ROWS, 0, 2)
    );
    assert_eq!(core.table_put(h, FIRST as u32, 1, &[7, 7]), 0);
    // the service reads a row back through the table: a column at a time, or the first bytes of one
    let (mut word, mut tag) = ([0u8; 4], [0u8; 2]);
    assert_eq!(core.table_read(h, FIRST as u32, 0, &mut word), 0);
    assert_eq!(core.table_read(h, FIRST as u32, 1, &mut tag), 0);
    assert_eq!((word, tag), (0x1000u32.to_be_bytes(), [7, 7]));
    assert_eq!(
        core.table_read(h, FIRST as u32, 1, &mut word),
        E_RANGE,
        "longer than the column"
    );
    assert_eq!(core.table_read(h, FIRST as u32, 2, &mut tag), E_RANGE);
    assert_eq!(core.table_read(h, 1, 0, &mut word), E_RANGE);
    assert_eq!(core.table_release(h, FIRST as u32), 0);
    // a vacated row reads as the vacant value
    assert_eq!(core.table_read(h, FIRST as u32, 0, &mut word), 0);
    assert_eq!(word, [0xee; 4]);
    assert_eq!(core.table_consumer(h, FIRST as u32), 0);
}

#[test]
fn a_held_row_keeps_the_number_for_the_service_and_park_hands_a_leased_row_back() {
    let (core, h) = core_with_table(Readers::UI);
    let a = A.0 + 1;
    assert_eq!(core.table_hold(h, FIRST as u32 + 2, 5, &row(0x5000, 5)), 0);
    assert_eq!(core.table_hold_free(h, 6, &row(0x6000, 6)), FIRST as i32);
    assert_eq!(
        core.table_add_at(h, FIRST as u32 + 2, a, 5, &row(0x5100, 1)),
        0
    );
    assert_eq!(core.table_park(h, FIRST as u32 + 2, &row(0x5000, 5)), 0);
    assert_eq!(core.table_consumer(h, FIRST as u32 + 2), 0);
    // the consumer's removal leaves held rows alone
    core.tables().vacate(A, false);
    assert_eq!(core.table_row(h, 5), FIRST as i32 + 2);
    assert_eq!(core.table_info(h).unwrap().held, 2);
}

#[test]
fn the_rows_a_handle_writes_belong_to_the_service_that_opened_it() {
    let (core, h) = core_with_table(Readers::TASK | Readers::UI);
    assert_eq!(core.table_add(h, A.0 + 1, 1, &row(0x1000, 1)), FIRST as i32);
    // the service stops: its rows hold vacant values at once and wait out the grace
    assert_eq!(core.tables().vacate(OWNER, true), 1);
    assert_eq!(core.tables().quiet(OWNER), Quiet::Wait);
    assert_eq!(core.table_row(h, 1), E_NOT_FOUND);
    core.tables().clock().pass(GRACE as u32);
    assert_eq!(core.tables().sweep(), 1);
    assert_eq!(core.tables().quiet(OWNER), Quiet::Yes);
    // the other package is no owner of anything
    assert_eq!(core.tables().quiet(A), Quiet::Yes);
}
