//! One site's list on the fake platform: the order of insertion, one owner as a list of one, removal in the middle, the words that are written and their order.
use super::*;
use crate::fake_platform::{FakePlatform, PlatformCall};
use crate::package::provider_rows::sort_key;
use dkrt_abi::profiles;
use dkrt_sdk::E_PLAN_FIT;

const ENTRY: u32 = 0x2000_0000;
const CELLS: u32 = 0x2000_1000;

fn setup(cells: u32) -> (FakePlatform, RowPool, SiteRows) {
    let f = FakePlatform::new(profiles::ALL[0]);
    f.put_code(ENTRY, &[0u8; 128]);
    f.put_code(CELLS, &[0u8; 512]);
    (
        f,
        RowPool::at(CELLS, cells * RowPool::BYTES),
        SiteRows::of(RelayEntry::at(ENTRY)),
    )
}

fn word(f: &FakePlatform, addr: u32) -> u32 {
    let mut b = [0u8; 4];
    unsafe { f.read_code(addr, &mut b) };
    u32::from_be_bytes(b)
}

unsafe fn add(
    rows: &SiteRows,
    f: &FakePlatform,
    pool: &mut RowPool,
    owner: u8,
    order: u32,
) -> Result<(), i32> {
    rows.insert(
        f,
        pool,
        owner,
        sort_key(Some(order), 0),
        0x4000_0000 + owner as u32,
        0x100 + owner as u32,
    )
}

#[test]
fn one_owner_is_a_list_of_one_cell_written_whole_before_it_is_linked() {
    let (f, mut pool, rows) = setup(4);
    unsafe { add(&rows, &f, &mut pool, 3, 0).unwrap() };
    let head = ENTRY + 32;
    assert_eq!(word(&f, head), CELLS, "the head is the cell");
    let cell = |w| word(&f, CELLS + w);
    assert_eq!(
        (cell(0), cell(4), cell(8), cell(12)),
        (0, 0x4000_0003, 0x103, 4),
        "next, row, arg, owner + 1"
    );
    let calls = f.calls.borrow();
    let at = |a: u32| {
        calls
            .iter()
            .position(|c| matches!(c, PlatformCall::Word { addr, .. } if *addr == a))
            .unwrap()
    };
    let flushed = calls
        .iter()
        .position(|c| matches!(c, PlatformCall::Flush { addr, len: 16 } if *addr == CELLS))
        .unwrap();
    assert!(
        at(CELLS + 12) < flushed && flushed < at(head),
        "the cell is complete and flushed before the one write that links it"
    );
    assert_eq!(
        calls
            .iter()
            .filter(|c| matches!(c, PlatformCall::Word { addr, .. } if *addr == head))
            .count(),
        1,
        "linking is one write"
    );
}

#[test]
fn rows_go_in_before_the_first_greater_key_and_an_equal_key_goes_after() {
    let (f, mut pool, rows) = setup(8);
    unsafe {
        for (owner, order) in [(1, 20), (2, 10), (3, 30), (4, 20), (5, 5)] {
            add(&rows, &f, &mut pool, owner, order).unwrap();
        }
        assert_eq!(rows.walk(&f, &pool), [5, 2, 1, 4, 3]);
        assert_eq!((rows.len(&f, &pool), rows.count_of(&f, &pool, 4)), (5, 1));
    }
}

#[test]
fn remove_owner_unlinks_the_head_a_middle_cell_and_the_last_and_frees_them_idempotently() {
    let (f, mut pool, rows) = setup(8);
    unsafe {
        for owner in 1..=5 {
            add(&rows, &f, &mut pool, owner, owner as u32).unwrap();
        }
        rows.remove_owner(&f, &mut pool, 1);
        rows.remove_owner(&f, &mut pool, 3);
        rows.remove_owner(&f, &mut pool, 5);
        assert_eq!(rows.walk(&f, &pool), [2, 4]);
        assert_eq!(pool.free(), 6);
        let before = f.calls.borrow().len();
        rows.remove_owner(&f, &mut pool, 3);
        rows.remove_owner(&f, &mut pool, 9);
        assert_eq!(
            f.calls.borrow().len(),
            before,
            "an owner with no row changes and writes nothing"
        );
        rows.remove_owner(&f, &mut pool, 2);
        rows.remove_owner(&f, &mut pool, 4);
        assert_eq!(word(&f, ENTRY + 32), 0, "an empty list is head 0");
        assert_eq!(pool.free(), 8);
    }
}

#[test]
fn a_full_row_pool_refuses_an_insert_and_leaves_the_list_and_memory_as_they_were() {
    let (f, mut pool, rows) = setup(2);
    unsafe {
        add(&rows, &f, &mut pool, 1, 1).unwrap();
        add(&rows, &f, &mut pool, 2, 2).unwrap();
        let before = f.calls.borrow().len();
        assert_eq!(add(&rows, &f, &mut pool, 3, 0), Err(E_PLAN_FIT));
        assert_eq!(f.calls.borrow().len(), before);
        assert_eq!(rows.walk(&f, &pool), [1, 2]);
    }
}

#[test]
fn an_owner_with_two_rows_loses_both() {
    let (f, mut pool, rows) = setup(4);
    unsafe {
        add(&rows, &f, &mut pool, 1, 1).unwrap();
        add(&rows, &f, &mut pool, 2, 2).unwrap();
        add(&rows, &f, &mut pool, 1, 3).unwrap();
        assert_eq!(rows.walk(&f, &pool), [1, 2, 1]);
        rows.remove_owner(&f, &mut pool, 1);
        assert_eq!(rows.walk(&f, &pool), [2]);
    }
}
