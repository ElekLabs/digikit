//! What `CoreApi::table_info` tells a service about one platform table (docs/plans/extensibility.md, section 3.2). A boundary type: its size is part of `SVC_ABI`.

/// The rows of one platform table, 12 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableInfo {
    /// Rows of the table (the descriptor's capacity).
    pub capacity: u16,
    /// The firmware number of row 0.
    pub first: u16,
    /// Rows leased to a consumer now.
    pub leased: u16,
    /// Rows a service holds with no consumer now.
    pub held: u16,
    /// Columns of a row.
    pub columns: u8,
    pub reserved: [u8; 3],
}
