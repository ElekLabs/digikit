//! `TableAt`: where a table is in a module's image. `ModuleMemory::table` is the one way to find one, so every entry of a `TableAt` lies inside the image.

use super::{ModuleMemory, TableEntry, TableReason, TableRefusal};

/// The address of the first entry, the stride (the `size` of the first entry) and the count. A count of 0 is no table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::package::bindings) struct TableAt {
    first: u32,
    stride: u32,
    count: u32,
}

impl TableAt {
    pub(in crate::package::bindings) const NONE: TableAt = TableAt {
        first: 0,
        stride: 0,
        count: 0,
    };

    pub(in crate::package::bindings) fn count(&self) -> u32 {
        self.count
    }

    /// Entry `i` (under `count`) of the table whose export is named `name`.
    pub(in crate::package::bindings) fn entry(&self, name: u32, i: u32) -> TableEntry {
        TableEntry::new(name, i, self.first + i * self.stride, self.stride)
    }
}

impl ModuleMemory {
    /// The table the exports `table` and `count` (name hashes) name. No export for the table, or a count of 0, is no table; a count over `limit`, a table without its count, a
    /// stride under `least` and a table that does not lie whole inside the image are refused.
    pub(in crate::package::bindings) fn table(
        &self,
        exports: &[u8],
        (table, count): (u32, u32),
        limit: u32,
        least: u32,
    ) -> Result<TableAt, TableRefusal> {
        let refused = |reason| TableRefusal::of(table, None, reason);
        let whole = refused(TableReason::NotWhole);
        let Some(first) = self.export(exports, table) else {
            return Ok(TableAt::NONE);
        };
        let count = self
            .word(self.export(exports, count).ok_or(whole)?)
            .ok_or(whole)?;
        if count > limit {
            return Err(refused(TableReason::OverLimit));
        }
        if count == 0 {
            return Ok(TableAt::NONE);
        }
        let stride = self.word(first).ok_or(whole)?;
        if stride < least {
            return Err(refused(TableReason::BadStride));
        }
        // every entry lies inside the image before any is read
        self.inside(first, count.checked_mul(stride).ok_or(whole)?)
            .ok_or(whole)?;
        Ok(TableAt {
            first,
            stride,
            count,
        })
    }
}
