//! Host-test fakes of the platform tables (docs/plans/extensibility.md, section 9): [`FakeRows`] (a `RowWriter` that keeps the bytes and records each write and the order of the
//! writes, and can leave a vacate unsettled), [`FakeClock`] (the UI passes as a test counts them), and the contract cases of `PlatformTable` over them (`table_contract`, test
//! only). One crate for the table and lifecycle fakes, below `dkrt-test-support` (whose `FakeCore` uses them).
#![deny(clippy::fn_to_numeric_cast_any)]
extern crate std;
mod clock;
mod row_store;
#[cfg(test)]
mod table_contract;
pub use clock::FakeClock;
pub use row_store::{FakeRows, Write};
