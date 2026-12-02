use super::ServiceTables;
use crate::{ReaderClock, RowId, RowWriter, TableError, TableHandle};
use dkrt_abi::package::PackageId;
use dkrt_abi::table_info::TableInfo;

// The service-facing verbs (`CoreApi::table*`). A row number is the firmware's; a consumer is a module record plus one (0 is nobody, so `Range`).
impl<W: RowWriter, K: ReaderClock> ServiceTables<'_, W, K> {
    /// A handle on table `name` for the provider that is starting. `Context` outside `start_in`, `Missing` when the image has no such table.
    pub fn open(&mut self, name: u32) -> Result<TableHandle, TableError> {
        let owner = self.starting.ok_or(TableError::Context)?;
        let index = self.tables.index_of(name).ok_or(TableError::Missing)?;
        Ok(TableHandle::new(owner, index))
    }

    pub fn info(&mut self, h: TableHandle) -> Result<TableInfo, TableError> {
        let t = table_of(&mut self.tables, h)?;
        let r = t.report();
        Ok(TableInfo {
            capacity: r.capacity,
            first: t.desc().first(),
            leased: r.leased,
            held: r.held,
            columns: t.desc().columns(),
            reserved: [0; 3],
        })
    }

    /// Leases the first free row to `consumer` under `key`; the row number.
    pub fn add(
        &mut self,
        h: TableHandle,
        consumer: u8,
        key: u32,
        row: &[u8],
    ) -> Result<u32, TableError> {
        let consumer = consumer_id(consumer)?;
        let (w, t) = (&mut self.writer, table_of(&mut self.tables, h)?);
        t.add(w, h.owner(), consumer, key, row).map(|r| r.0 as u32)
    }

    pub fn add_at(
        &mut self,
        h: TableHandle,
        at: u32,
        consumer: u8,
        key: u32,
        row: &[u8],
    ) -> Result<(), TableError> {
        let (consumer, at) = (consumer_id(consumer)?, row_id(at)?);
        let (w, t) = (&mut self.writer, table_of(&mut self.tables, h)?);
        t.add_at(w, h.owner(), at, consumer, key, row)
    }

    pub fn hold(
        &mut self,
        h: TableHandle,
        at: u32,
        key: u32,
        row: &[u8],
    ) -> Result<(), TableError> {
        let at = row_id(at)?;
        let (w, t) = (&mut self.writer, table_of(&mut self.tables, h)?);
        t.hold(w, h.owner(), at, key, row)
    }

    pub fn hold_free(&mut self, h: TableHandle, key: u32, row: &[u8]) -> Result<u32, TableError> {
        let (w, t) = (&mut self.writer, table_of(&mut self.tables, h)?);
        t.hold_free(w, h.owner(), key, row).map(|r| r.0 as u32)
    }

    pub fn park(&mut self, h: TableHandle, at: u32, row: &[u8]) -> Result<(), TableError> {
        let at = row_id(at)?;
        let (w, t) = (&mut self.writer, table_of(&mut self.tables, h)?);
        t.park(w, at, row)
    }

    pub fn put(
        &mut self,
        h: TableHandle,
        at: u32,
        column: u8,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let at = row_id(at)?;
        let (w, t) = (&mut self.writer, table_of(&mut self.tables, h)?);
        t.put(w, at, column, bytes)
    }

    pub fn release(&mut self, h: TableHandle, at: u32) -> Result<(), TableError> {
        let at = row_id(at)?;
        let (w, t) = (&mut self.writer, table_of(&mut self.tables, h)?);
        t.release(w, at)
    }

    /// Reads the first `out.len()` bytes of column `column` of row `at` into `out`. The bytes the firmware reads there now; a free row reads as its vacant value.
    pub fn read(
        &mut self,
        h: TableHandle,
        at: u32,
        column: u8,
        out: &mut [u8],
    ) -> Result<(), TableError> {
        let at = row_id(at)?;
        let (w, t) = (&self.writer, table_of(&mut self.tables, h)?);
        t.read(w, at, column, out)
    }

    /// The row of a live key; `NotLive` when none has it.
    pub fn row(&mut self, h: TableHandle, key: u32) -> Result<u32, TableError> {
        table_of(&mut self.tables, h)?
            .row_of(key)
            .map(|r| r.0 as u32)
            .ok_or(TableError::NotLive)
    }

    /// The consumer of a row as the table codes it (module record plus one; 0: none). Any task may ask: one byte.
    pub fn consumer(&mut self, h: TableHandle, at: u32) -> Result<u8, TableError> {
        let at = row_id(at)?;
        Ok(table_of(&mut self.tables, h)?.consumer_of(at))
    }
}

fn consumer_id(code: u8) -> Result<PackageId, TableError> {
    code.checked_sub(1).map(PackageId).ok_or(TableError::Range)
}

fn row_id(at: u32) -> Result<RowId, TableError> {
    u16::try_from(at).map(RowId).map_err(|_| TableError::Range)
}

fn table_of<'t, 'a>(
    tables: &'t mut crate::PlatformTables<'a>,
    h: TableHandle,
) -> Result<&'t mut crate::PlatformTable<'a>, TableError> {
    if !h.valid() {
        return Err(TableError::Context);
    }
    tables.at_mut(h.index()).ok_or(TableError::Context)
}
