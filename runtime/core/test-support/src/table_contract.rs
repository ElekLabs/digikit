//! The contract cases of the platform tables over the fakes (docs/plans/extensibility.md, section 9: T1 to T4, the stuck rule, quiet and the report), run against the real
//! [`PlatformTable`] and [`FakeRows`]. `lease` holds the cases that fill rows, `retire` those that take them away. Phase 1 runs the same cases over a service on the
//! fixture table.
extern crate std;

use crate::{FakeClock, FakeRows};
use dkrt_abi::package::PackageId;
use dkrt_tables::{PlatformTable, Readers, RowId, TableDesc};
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

/// A table of four rows and two columns (a 4-byte pointer word and 2 bytes), opened by [`OWNER`], over rows whose vacant byte is 0xee.
fn setup(readers: u8) -> (PlatformTable, FakeRows, FakeClock) {
    let desc = TableDesc::new(NAME, ROWS, FIRST, readers, &[4, 2]).unwrap();
    let mut table = PlatformTable::bind(desc);
    table.open(OWNER).unwrap();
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
