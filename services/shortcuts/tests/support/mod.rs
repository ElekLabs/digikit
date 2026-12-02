#![allow(dead_code)] // each test file uses some of it
//! Shared by the test files of the service: the owner over a routine address that names no code, and a core whose image has the shared table `key_subscribers`.
use dkrt_abi::provider::name_hash;
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::{KeyRoutine, TABLE};
use dkrt_test_support::{FakeCore, Readers, TableDesc};

/// The address the fake routine stands for.
pub const ROUTINE: u32 = 0x4011_0040;
/// Rows of the fake table (the device value is 16; a test that fills it needs the number).
pub const ROWS: u16 = 3;
/// The firmware number of the first row.
pub const FIRST: u16 = 0;

pub struct FakeRoutine;

impl KeyRoutine for FakeRoutine {
    fn address() -> u32 {
        ROUTINE
    }
}

/// The owner of the tests.
pub type Owner = Shortcuts<FakeRoutine>;

/// The shared table `key_subscribers` as `core/input` describes it: one column of routine pointers, read in the UI task, null when vacant.
pub fn table() -> TableDesc {
    TableDesc::new(name_hash(TABLE), ROWS, FIRST, Readers::UI, 1, 0, &[4]).unwrap()
}

/// A core whose image has the table.
pub fn core_with_table() -> FakeCore {
    let core = FakeCore::new();
    core.set_tables(&[table()], 0);
    core
}
