use super::*;
use dkrt_test_support::FakeCore;
use std::vec::Vec;

const STOCK: [u32; 7] = [3, 0, 1, 2, 4, 5, 6];

fn run(positions: &[u32]) -> Vec<u32> {
    let mut list = [0u32; MAX_TYPES];
    let n = order(&STOCK, positions, 7, &mut list);
    list[..n].to_vec()
}

#[test]
fn entries_sit_at_their_positions_in_row_order() {
    // row 0 (type 7) at 2, row 1 (type 8) at the end, row 2 (type 9) at 0
    assert_eq!(run(&[2, 255, 0]), [9, 3, 0, 7, 1, 2, 4, 5, 6, 8]);
}

#[test]
fn a_position_above_the_length_is_the_end() {
    assert_eq!(run(&[255, 255]), [3, 0, 1, 2, 4, 5, 6, 7, 8]);
}

#[test]
fn a_gap_row_is_not_listed_and_takes_no_place() {
    assert_eq!(run(&[GAP, 1, GAP]), [3, 8, 0, 1, 2, 4, 5, 6]);
}

#[test]
fn no_rows_leave_the_stock_order() {
    assert_eq!(run(&[]), STOCK);
}

/// The image of the tests: the stock order at `STOCK_AT`, five registry rows from type 5 (types 5 and 6 are rows of the registry that are not reserved, 7 .. 9 are reserved) of 64
/// bytes with the position at 48 and the name pointer at 56; the reserved row of type 8 has no name.
const STOCK_AT: u32 = 0x4700_0000;
const ROWS: u32 = 0x4701_0000;

fn registry() -> MachineList {
    MachineList {
        stock: STOCK_AT,
        first: 5,
        count: 5,
        rows: ROWS,
        row_size: 64,
        o_pos: 48,
        dyn0: 7,
        dyn_n: 3,
        o_name: 56,
    }
}

fn image(positions: [u32; 5], named: [bool; 5]) -> FakeCore {
    let core = FakeCore::new();
    let (empty, filled) = (0x4702_0000u32, 0x4702_0010u32);
    let mut mem = core.mem.borrow_mut();
    mem.insert(empty, 0);
    mem.insert(filled, 0x5000_0000);
    // the stock order of 5 types: 3, 0, 1, 2, 4
    for (i, t) in [3u32, 0, 1, 2, 4].iter().enumerate() {
        mem.insert(STOCK_AT + 4 * i as u32, *t);
    }
    for k in 0..5u32 {
        mem.insert(ROWS + k * 64 + 48, positions[k as usize]);
        mem.insert(
            ROWS + k * 64 + 56,
            if named[k as usize] { filled } else { empty },
        );
    }
    drop(mem);
    core
}

fn words(core: &FakeCore, at: u32, n: u32) -> Vec<u32> {
    (0..n).map(|i| core.mem.borrow()[&(at + 4 * i)]).collect()
}

/// The list is the stock order with the rows by position, without the reserved rows that have no name: a registry row that is not reserved stays with an empty name.
#[test]
fn the_list_has_the_rows_by_position_and_leaves_out_the_reserved_rows_that_have_no_name() {
    // types 5 and 6 not reserved (names empty, kept), 7 filled, 8 reserved and free, 9 filled; types 7 and 9 at positions 1 and the end
    let core = image([255, 255, 1, 255, 255], [false, false, true, false, true]);
    let dest = 0x4710_0000;
    let n = unsafe { registry().list(&core, dest) };
    assert_eq!(words(&core, dest, n), [3, 7, 0, 1, 2, 4, 5, 6, 9]);
}

#[test]
fn a_gap_row_and_a_row_with_no_name_are_not_in_the_list_but_a_listed_one_that_is_not_reserved_is() {
    let core = image([GAP, 255, 255, 255, GAP], [true, true, true, true, true]);
    let dest = 0x4710_0000;
    let n = unsafe { registry().list(&core, dest) };
    assert_eq!(words(&core, dest, n), [3, 0, 1, 2, 4, 6, 7, 8]);
}

/// A reserved row that was vacated reads the gap row's name word, the pointer at the empty string: it is left out. A name word of 0 is no address to read: also left out.
#[test]
fn a_vacated_reserved_row_has_the_empty_string_for_a_name_and_a_zero_name_is_left_out_too() {
    let core = image([255, 255, 1, 255, 255], [false, false, true, false, true]);
    let dest = 0x4710_0000;
    // type 8 (row 3): the vacated row's name word points at the empty string; type 9 (row 4) has none at all
    core.mem.borrow_mut().insert(ROWS + 4 * 64 + 56, 0);
    let n = unsafe { registry().list(&core, dest) };
    assert_eq!(words(&core, dest, n), [3, 7, 0, 1, 2, 4, 5, 6]);
}

#[test]
fn a_registry_that_does_not_fit_or_no_stock_list_gives_an_empty_list() {
    let core = image([255; 5], [true; 5]);
    let none = MachineList {
        stock: 0,
        ..registry()
    };
    assert_eq!(unsafe { none.list(&core, 0x4710_0000) }, 0);
    let big = MachineList {
        first: 40,
        count: 30,
        ..registry()
    };
    assert_eq!(unsafe { big.list(&core, 0x4710_0000) }, 0);
}

/// The getter's vector: begin from the allocator, end after the listed types, capacity the whole buffer; the caller frees it with the firmware's delete.
#[test]
fn the_vector_the_getter_returns_has_the_list_in_a_buffer_of_the_allocator() {
    let core = image([255, 255, 1, 255, 255], [false, false, true, false, true]);
    let (slot, buffer) = (0x4720_0000u32, 0x4730_0000u32);
    let asked = std::cell::Cell::new(0);
    unsafe {
        registry().vector(&core, slot, |bytes| {
            asked.set(bytes);
            buffer
        })
    };
    assert_eq!(
        asked.get(),
        4 * MAX_TYPES as u32,
        "room for the longest list"
    );
    assert_eq!(
        words(&core, slot, 3),
        [buffer, buffer + 4 * 9, buffer + 4 * MAX_TYPES as u32]
    );
    assert_eq!(words(&core, buffer, 9), [3, 7, 0, 1, 2, 4, 5, 6, 9]);
}

#[test]
fn an_allocator_that_has_no_memory_gives_an_empty_vector() {
    let core = image([255; 5], [true; 5]);
    let slot = 0x4720_0000u32;
    for (i, v) in [7u32, 8, 9].iter().enumerate() {
        core.mem.borrow_mut().insert(slot + 4 * i as u32, *v);
    }
    unsafe { registry().vector(&core, slot, |_| 0) };
    assert_eq!(words(&core, slot, 3), [0, 0, 0]);
}
