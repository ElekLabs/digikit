//! The row pool: the free cells, their order of taking, the key of a taken cell, a full pool and giving back.
use super::*;
use crate::package::provider_rows::sort_key;

const BASE: u32 = 0x2000_0000;

#[test]
fn cells_are_taken_lowest_first_each_with_its_key_and_a_given_back_cell_is_reused() {
    let mut p = RowPool::at(BASE, 4 * RowPool::BYTES);
    let (a, b) = (
        p.take(sort_key(Some(1), 7)).unwrap(),
        p.take(sort_key(None, 3)).unwrap(),
    );
    assert_eq!((p.addr(a), p.addr(b)), (BASE, BASE + 16));
    assert_eq!(
        (p.key(a), p.key(b)),
        (sort_key(Some(1), 7), sort_key(None, 3))
    );
    assert_eq!(p.free(), 2);
    p.give_back(a);
    p.give_back(a);
    assert_eq!(p.free(), 3, "giving a cell back twice frees it once");
    assert_eq!(
        p.take(sort_key(Some(9), 1)),
        Ok(a),
        "the lowest free cell is the one given back"
    );
}

#[test]
fn a_full_pool_refuses_with_plan_fit_and_changes_nothing() {
    let mut p = RowPool::at(BASE, 2 * RowPool::BYTES);
    p.take(sort_key(None, 0)).unwrap();
    p.take(sort_key(None, 0)).unwrap();
    assert_eq!(p.take(sort_key(None, 0)), Err(E_PLAN_FIT));
    assert_eq!(p.free(), 0);
    assert_eq!(
        RowPool::EMPTY.free(),
        0,
        "the pool that is not located has no cell"
    );
}

#[test]
fn a_cell_is_found_by_its_address_only_while_it_is_taken() {
    let mut p = RowPool::at(BASE, 4 * RowPool::BYTES);
    let a = p.take(sort_key(None, 0)).unwrap();
    assert_eq!(p.taken_at(BASE), Some(a));
    assert_eq!(p.taken_at(BASE + 16), None, "a free cell");
    assert_eq!(p.taken_at(BASE + 4), None, "inside a cell");
    assert_eq!(p.taken_at(BASE - 16), None, "before the block");
    p.give_back(a);
    assert_eq!(p.taken_at(BASE), None);
}

#[test]
fn the_pool_holds_at_most_relay_rows_cells_and_all_zero_is_the_empty_pool() {
    assert_eq!(
        RowPool::at(BASE, 1 << 20).free(),
        dkheader::RELAY_ROWS as usize
    );
    // SAFETY: every field is an integer or an array of integers and bools (the key tuple), all zero is valid: the static of the loader is zero-initialised
    let zero: RowPool = unsafe { core::mem::zeroed() };
    assert_eq!(
        (zero.base, zero.cells, zero.taken, zero.keys),
        (0, 0, 0, RowPool::EMPTY.keys)
    );
}
