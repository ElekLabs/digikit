//! `TableRefusal`: why a table of a module does not read. The table is named by the name hash of its export; what that table is, and what else can be wrong with its entries, is the
//! caller's business.

/// Why.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::package::bindings) enum TableReason {
    /// A table without its count, a count or a first entry that cannot be read, or entries that do not lie whole inside the image.
    NotWhole,
    /// A count over the caller's limit.
    OverLimit,
    /// A stride (the `size` of the first entry) under the least an entry has.
    BadStride,
    /// A field of an entry that cannot be read.
    OutsideImage,
}

/// The table (the name hash of its export), the entry that is wrong (`None`: the table as a whole) and why.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::package::bindings) struct TableRefusal {
    table: u32,
    entry: Option<u32>,
    reason: TableReason,
}

impl TableRefusal {
    pub(super) const fn of(table: u32, entry: Option<u32>, reason: TableReason) -> TableRefusal {
        TableRefusal {
            table,
            entry,
            reason,
        }
    }

    pub(in crate::package::bindings) fn table(&self) -> u32 {
        self.table
    }

    pub(in crate::package::bindings) fn entry(&self) -> Option<u32> {
        self.entry
    }

    pub(in crate::package::bindings) fn reason(&self) -> TableReason {
        self.reason
    }
}
