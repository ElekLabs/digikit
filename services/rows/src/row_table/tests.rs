use super::*;
use crate::ParamRow;
use dkrt_sdk::{E_EXISTS, E_MISSING};
use dkrt_test_support::FakeCore;

const FIRST: u32 = 40;

/// An image whose `rows_info` has a parameter table of 4 rows from code 40 (rows of 60 bytes, vacant value the row of code 7).
fn core() -> FakeCore {
    let mut core = FakeCore::new();
    let mut t = std::vec![0u32; crate::rows_info::w::WORDS];
    t[crate::rows_info::w::P_TABLE] = 0x8000;
    t[crate::rows_info::w::PF_SIZE] = 60;
    t[crate::rows_info::w::P_DYN0] = FIRST;
    t[crate::rows_info::w::P_DYN_N] = 4;
    t[crate::rows_info::w::RESERVE_TEMPLATE] = 7;
    core.set_rows_info(t);
    core.place_param_blocks(crate::param_blocks);
    core
}

fn open(core: &FakeCore) -> RowTable {
    core.as_service(|| RowTable::open(core, crate::MACHINE))
        .unwrap()
}

#[test]
fn a_table_the_image_lacks_is_not_opened_and_a_closed_table_refuses_every_verb() {
    let bare = FakeCore::new();
    assert_eq!(
        bare.as_service(|| RowTable::open(&bare, crate::MACHINE))
            .err(),
        Some(E_MISSING)
    );
    let closed = RowTable::CLOSED;
    let row = ParamRow::new(15);
    assert_eq!(closed.release(&bare, 1), E_MISSING);
    assert!(closed.add_at(&bare, 1, 1, 1, &row).is_err());
    assert_eq!(closed.consumer(&bare, 1), 0);
    assert_eq!((closed.used(&bare), closed.free(&bare)), (0, 0));
}

#[test]
fn rows_are_leased_to_a_consumer_counted_and_given_back_by_the_table() {
    let core = core();
    let t = open(&core);
    assert_eq!((t.first(), t.capacity(), t.free(&core)), (FIRST, 4, 4));
    let row = ParamRow::new(15);
    t.add_at(&core, FIRST + 1, 3, 100, &row).unwrap();
    t.add_at(&core, FIRST + 2, 5, 101, &row).unwrap();
    assert_eq!(t.consumers::<_, 4>(&core), [0, 3, 5, 0]);
    assert_eq!((t.used(&core), t.free(&core)), (2, 2));
    // a key is the table's too: a second row with the key is refused, and a leased row cannot be taken
    assert_eq!(t.add_at(&core, FIRST + 3, 3, 100, &row), Err(E_EXISTS));
    assert!(t.add_at(&core, FIRST + 1, 3, 102, &row).is_err());
    // a row given back is free; the consumer's stop frees what it leased
    assert_eq!(t.release(&core, FIRST + 1), 0);
    core.tables().vacate(dkrt_abi::package::PackageId(4), false);
    assert_eq!(t.consumers::<_, 4>(&core), [0, 0, 0, 0]);
}

#[test]
fn a_row_the_table_writes_is_the_lowered_bytes_and_a_vacated_one_the_template_row() {
    let core = core();
    let t = open(&core);
    let mut row = ParamRow::new(15);
    row.set(0, 0xdead_beef);
    row.set(14, 7);
    unsafe { dkrt_abi::mem::FwMem::wr(&core, 0x8000 + 60 * 7, 0x0102_0304) };
    t.add_at(&core, FIRST, 1, 1, &row).unwrap();
    let at = 0x8000 + 60 * FIRST;
    unsafe {
        use dkrt_abi::mem::FwMem;
        assert_eq!((core.rd(at), core.rd(at + 56)), (0xdead_beef, 7));
    }
    core.tables().vacate(dkrt_abi::package::PackageId(0), false);
    unsafe { assert_eq!(dkrt_abi::mem::FwMem::rd(&core, at), 0x0102_0304) };
}

#[test]
fn a_held_row_survives_its_consumer_is_parked_over_and_read_back_through_the_table() {
    let core = core();
    let t = open(&core);
    let mut row = ParamRow::new(15);
    row.set(0, 0x1111_1111);
    row.set(3, 0x3333_3333);
    t.add_at(&core, FIRST, 2, 7, &row).unwrap();
    // the table gives the first words back: the service asks the table, not the address
    assert_eq!(
        (t.word(&core, FIRST, 0), t.word(&core, FIRST, 3)),
        (0x1111_1111, 0x3333_3333)
    );
    let mut two = [0u8; 8];
    assert_eq!(t.read(&core, FIRST, 0, &mut two), 0);
    assert_eq!(two, [0x11, 0x11, 0x11, 0x11, 0, 0, 0, 0]);
    // the module that leases it reloads: the service parks the row with its own bytes, so the module's stop leaves it
    let mut kept = ParamRow::new(15);
    kept.set(0, 0xaaaa_aaaa);
    t.park(&core, FIRST, &kept).unwrap();
    assert_eq!(t.consumer(&core, FIRST), 0);
    core.tables().vacate(dkrt_abi::package::PackageId(1), false);
    assert_eq!(t.word(&core, FIRST, 0), 0xaaaa_aaaa);
    assert_eq!(t.used(&core), 1, "held rows count as used");
    // a free row is held for a number nobody has now; a row that is not free refuses
    t.hold(&core, FIRST + 1, 8, &kept).unwrap();
    assert!(t.hold(&core, FIRST + 1, 9, &kept).is_err());
    // the new copy takes the held row over; release gives a row back
    t.add_at(&core, FIRST, 3, 7, &row).unwrap();
    assert_eq!(t.consumer(&core, FIRST), 3);
    assert_eq!(t.release(&core, FIRST + 1), 0);
    // a service stop rewrites what it wrote
    core.tables()
        .vacate(dkrt_test_support::SERVICE_PACKAGE, true);
    assert_eq!(t.used(&core), 0);
}

#[test]
fn a_closed_table_reads_nothing() {
    let core = FakeCore::new();
    let mut b = [0u8; 4];
    assert_eq!(RowTable::CLOSED.read(&core, 1, 0, &mut b), E_MISSING);
    assert_eq!(RowTable::CLOSED.word(&core, 1, 0), 0);
}
