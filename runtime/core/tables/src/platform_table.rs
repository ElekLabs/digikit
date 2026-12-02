use crate::row::{Row, RowState};
use crate::{RowId, TableDesc, TableError, TableReport};
use dkrt_abi::package::PackageId;

mod fill;
mod take;

/// One platform table: the rows of one firmware table, who wrote and who leases each, and when a vacated row may be used again. The row state lives in the image's reserve
/// (`dk_table_desc.state`), which the table borrows. Filling verbs (`fill.rs`): add, add_at, hold, hold_free, park, put, release. Taking verbs (`take.rs`): vacate_consumer,
/// remove_owner, sweep, quiet, abandon.
///
/// 1. A vacate replaces every column of the row with its vacant value at once; vacant values are platform-owned.
/// 2. A module's rows are free at once: no row holds a pointer into a module.
/// 3. Numbers are the service's policy: the table never renumbers.
/// 4. `park` turns a leased row into a held row at once.
/// 5. Every write is masked and published last (the writer's part; the table fills the columns backwards).
/// 6. `remove_owner` leaves no pointer into the service: its rows hold vacant values and wait out the grace.
/// 7. The table holds no holder check: a row records the service that wrote it, nothing says who may write the table.
pub struct PlatformTable<'a> {
    desc: TableDesc,
    rows: &'a mut [Row],
}

/// The coding of a package in a row: its id plus one, so 0 is nobody.
pub(crate) fn code(p: PackageId) -> u8 {
    p.0.saturating_add(1)
}

impl<'a> PlatformTable<'a> {
    /// The table of `desc` over its row-state block. `Size` when the block has fewer rows than the descriptor. The block is the zeroed reserve of the image: `bind` does not clear it.
    pub fn bind(desc: TableDesc, rows: &'a mut [Row]) -> Result<PlatformTable<'a>, TableError> {
        if rows.len() < desc.capacity() as usize {
            return Err(TableError::Size);
        }
        Ok(PlatformTable { desc, rows })
    }

    pub fn desc(&self) -> &TableDesc {
        &self.desc
    }

    /// The row of a live (leased or held) key.
    pub fn row_of(&self, key: u32) -> Option<RowId> {
        self.rows()
            .iter()
            .position(|r| r.live() && r.key() == key)
            .map(|i| RowId(self.desc.first() + i as u16))
    }

    /// The consumer of a row as the row codes it (package id plus one; 0: free, held, or not in the table). One byte, so any task may read it.
    pub fn consumer_of(&self, at: RowId) -> u8 {
        self.index(at).map_or(0, |i| self.rows[i].consumer())
    }

    /// Reads the first `out.len()` bytes of one column of row `at` into `out` through the writer: the table is the one owner of its rows' bytes, so a service that needs a row back asks here (a free row reads as its
    /// vacant value). `Range` for a row not in the table, and what the writer refuses (`Column`, `Size`).
    pub fn read(
        &self,
        w: &impl crate::RowWriter,
        at: RowId,
        column: u8,
        out: &mut [u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        w.read(&self.desc, i as u16, column, out)
    }

    pub fn report(&self) -> TableReport {
        let count = |s: RowState| self.rows().iter().filter(|r| r.state() == s).count() as u16;
        TableReport {
            name: self.desc.name(),
            capacity: self.desc.capacity(),
            leased: count(RowState::Leased),
            held: count(RowState::Held),
            retiring: count(RowState::Retiring),
            stuck: count(RowState::Stuck),
        }
    }

    /// The place of `at` in the table.
    fn index(&self, at: RowId) -> Result<usize, TableError> {
        let i =
            at.0.checked_sub(self.desc.first())
                .ok_or(TableError::Range)? as usize;
        if i < self.desc.capacity() as usize {
            Ok(i)
        } else {
            Err(TableError::Range)
        }
    }

    fn rows(&self) -> &[Row] {
        &self.rows[..self.desc.capacity() as usize]
    }

    fn rows_mut(&mut self) -> &mut [Row] {
        let n = self.desc.capacity() as usize;
        &mut self.rows[..n]
    }
}
