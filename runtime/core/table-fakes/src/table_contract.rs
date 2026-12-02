//! The contract cases of the platform tables over the fakes (docs/plans/extensibility.md, section 12: T1 to T4, T6 and K1 as far as the pure crate sees them, plus quiet and
//! the report), run against the real [`PlatformTable`] and [`FakeRows`]. `lease` holds the cases that fill rows, `retire` those that take them away. T5 (a module-range
//! check) belongs to the row writer that knows the module ranges, L1 to the lifecycle. Phase 1 runs the same cases over a service on the fixture table.
extern crate std;

use crate::{FakeClock, FakeRows};
use dkrt_abi::package::PackageId;
use dkrt_tables::{PlatformTable, Readers, Row, RowId, TableDesc};
use std::vec::Vec;

mod lease;
mod retire;

/// The first firmware number of the test table, so a number differs from a row's place.
const FIRST: u16 = 7;
const NAME: u32 = 0x7461_626c;
/// Rows of the test table.
const ROWS: u16 = 4;
const OWNER: PackageId = PackageId(1);
const A: PackageId = PackageId(2);
const B: PackageId = PackageId(3);

/// UI passes between `remove_owner` and the free of a task-read table's rows.
const GRACE: u8 = 3;

/// The row-state block of a test table: leaked, so a table borrows it for the whole test.
fn block(rows: u16) -> &'static mut [Row] {
    std::boxed::Box::leak(std::vec![Row::FREE; rows as usize].into_boxed_slice())
}

/// A table of four rows and two columns (a 4-byte pointer word and 2 bytes) over rows whose vacant byte is 0xee. A table a task reads has [`GRACE`], the others 0.
fn setup(readers: u8) -> (PlatformTable<'static>, FakeRows, FakeClock) {
    let grace = if readers & Readers::TASK != 0 {
        GRACE
    } else {
        0
    };
    let desc = TableDesc::new(NAME, ROWS, FIRST, readers, 0, grace, &[4, 2]).unwrap();
    let table = PlatformTable::bind(desc, block(ROWS)).unwrap();
    (table, FakeRows::new(0xee), FakeClock::default())
}

fn at(row: u16) -> RowId {
    RowId(FIRST + row)
}

/// A row whose pointer word is `word` and whose other column is `tag`.
fn row(word: u32, tag: u8) -> Vec<u8> {
    let mut b = word.to_be_bytes().to_vec();
    b.extend([tag, tag]);
    b
}
