//! The row tables a service keeps in statics of its own, as the suite sees them.
use super::*;

/// The row tables a service keeps in statics of its own (`DKRT_*`, not in the loader's `DspState`): a view of their bytes for the snapshots, the reset to the start state
/// that a fresh core has, the bytes a release leaves other than at the start, and the views of the cases that compare a module loaded beside a parked row: the bytes
/// without the placeholder rows and with the rows in the order of their types. A service without row tables has `Rows::NONE`.
#[derive(Clone, Copy)]
pub struct Rows {
    /// The bytes of the service's row tables now.
    pub bytes: fn() -> Vec<u8>,
    /// Back to the start state (zero): a core starts with the tables as the static was linked.
    pub reset: fn(),
    /// `(byte offset in `bytes`, value)` pairs a release leaves other than at the start, on purpose. Each entry has a reason in the fixture.
    pub kept: fn(&FakeCore, usize, u8) -> bool,
    /// The bytes with each MISSING placeholder row as a free row (a comparison of services that park the rows of absent modules leaves out the row bytes that are not the
    /// module's own). The identity for a service that parks no row.
    pub without_placeholders: fn(&[u8]) -> Vec<u8>,
    /// The bytes (already `without_placeholders`) with the rows in the order of their types, free rows last, and the row masks following: a module loaded beside a parked row
    /// has its row at another index than the same module loaded alone, and its words are compared by type. The identity for a service that parks no row.
    pub by_type: fn(&[u8]) -> Vec<u8>,
    /// The number of rows that are placeholders in the bytes.
    pub placeholder_rows: fn(&[u8]) -> usize,
}

impl Rows {
    /// A service with no row tables.
    pub const NONE: Rows = Rows {
        bytes: Vec::new,
        reset: || {},
        kept: |_, _, _| false,
        without_placeholders: |b| b.to_vec(),
        by_type: |b| b.to_vec(),
        placeholder_rows: |_| 0,
    };
}
