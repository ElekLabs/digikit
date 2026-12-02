use super::*;
use crate::FakeCore;
use dkrt_abi::mem::FwMem;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::name_hash;
use dkrt_tables::Readers;

const NAME: &str = "mem_rows_test";
const FIRST: u16 = 10;
/// Row 0 of the table lies at 0x1000; the vacant value is the row before it (0x1000 - 8).
const BASE: u32 = 0x1000;

fn core() -> (FakeCore, TableDesc) {
    let core = FakeCore::new();
    let d = TableDesc::new(name_hash(NAME), 3, FIRST, Readers::UI, 0, 0, &[8]).unwrap();
    core.set_tables(&[d], 0xee);
    core.place_table(&d, &[ColumnPlace::with_vacant_row(BASE, 8, -1)]);
    // the vacant row
    unsafe {
        core.wr(BASE - 8, 0x1111_2222);
        core.wr(BASE - 4, 0x3333_4444);
    }
    (core, d)
}

fn handle(core: &FakeCore) -> i32 {
    core.tables().begin_start(PackageId(20));
    let h = dkrt_abi::core_api::CoreApi::table(core, name_hash(NAME));
    core.tables().end_start();
    h
}

#[test]
fn a_row_a_table_fills_is_in_the_fake_memory_where_firmware_memory_has_it() {
    let (core, _) = core();
    let h = handle(&core) as u32;
    let row = [1, 2, 3, 4, 5, 6, 7, 8];
    let at = dkrt_abi::core_api::CoreApi::table_add(&core, h, 1, 77, &row);
    assert_eq!(at, FIRST as i32);
    unsafe {
        assert_eq!(core.rd(BASE), 0x0102_0304);
        assert_eq!(core.rd(BASE + 4), 0x0506_0708);
    }
}

#[test]
fn a_vacated_row_holds_the_vacant_row_and_a_released_one_too() {
    let (core, _) = core();
    let h = handle(&core) as u32;
    let api = |f: &dyn Fn(&FakeCore) -> i32| f(&core);
    assert_eq!(
        api(&|c| dkrt_abi::core_api::CoreApi::table_add(c, h, 1, 1, &[9; 8])),
        FIRST as i32
    );
    assert_eq!(
        api(&|c| dkrt_abi::core_api::CoreApi::table_add(c, h, 1, 2, &[8; 8])),
        FIRST as i32 + 1
    );
    // the consumer's stop vacates its rows: both hold the vacant row
    core.tables().vacate(PackageId(0), false);
    unsafe {
        for row in 0..2 {
            assert_eq!(core.rd(BASE + 8 * row), 0x1111_2222, "row {row}");
            assert_eq!(core.rd(BASE + 8 * row + 4), 0x3333_4444, "row {row}");
        }
    }
    // a verb release does the same
    assert_eq!(
        dkrt_abi::core_api::CoreApi::table_add(&core, h, 1, 3, &[7; 8]),
        FIRST as i32
    );
    assert_eq!(
        dkrt_abi::core_api::CoreApi::table_release(&core, h, FIRST as u32),
        0
    );
    unsafe { assert_eq!(core.rd(BASE), 0x1111_2222) };
}

#[test]
fn a_table_that_is_not_placed_leaves_the_memory_alone() {
    let core = FakeCore::new();
    let d = TableDesc::new(name_hash(NAME), 2, FIRST, Readers::UI, 0, 0, &[4]).unwrap();
    core.set_tables(&[d], 0xee);
    let h = handle(&core) as u32;
    assert_eq!(
        dkrt_abi::core_api::CoreApi::table_add(&core, h, 1, 1, &[1, 2, 3, 4]),
        FIRST as i32
    );
    assert!(core.mem.borrow().is_empty());
    assert_eq!(core.tables().writer().column(&d, 0, 0), [1, 2, 3, 4]);
}
