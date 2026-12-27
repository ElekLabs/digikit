//! [`Table`]: an array of entries and its count. [`Table::read`] is the one way to find one, so every entry of a `Table` lies inside the image.

use crate::{Entry, Memory, TableFault};

/// The address of the first entry, the stride (the `size` of the first entry) and the count. A count of 0 is no table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Table {
    first: u32,
    stride: u32,
    count: u32,
}

impl Table {
    pub const NONE: Table = Table {
        first: 0,
        stride: 0,
        count: 0,
    };

    /// The table whose first entry is at `first` and whose count is the word at `count_at`. A count of 0 is [`Table::NONE`], whatever is at `first`; one over `most` is refused before the
    /// table is read. `judge` sees the stride and the count before the entries are checked to lie inside the image.
    pub fn read<M: Memory, E>(
        memory: &M,
        first: u32,
        count_at: u32,
        most: u32,
        judge: impl FnOnce(u32, u32) -> Result<(), E>,
    ) -> Result<Table, TableFault<E>> {
        let count = memory.plain(count_at).map_err(TableFault::Count)?;
        if count == 0 {
            return Ok(Table::NONE);
        }
        if count > most {
            return Err(TableFault::OverLimit(count));
        }
        let stride = Entry::read(memory, first).map_err(TableFault::Size)?.size();
        judge(stride, count).map_err(TableFault::Refused)?;
        count
            .checked_mul(stride)
            .filter(|&len| memory.contains(first, len))
            .ok_or(TableFault::NotWhole)?;
        Ok(Table {
            first,
            stride,
            count,
        })
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// Entry `i` (under `count`), of the table's stride.
    pub fn entry(&self, i: u32) -> Entry {
        Entry::sized(self.first + i * self.stride, self.stride)
    }
}

#[cfg(test)]
mod tests;
