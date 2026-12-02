use super::{code, PlatformTable};
use crate::row::{Row, RowState};
use crate::{RowId, RowWriter, TableError};
use dkrt_abi::package::PackageId;

// Filling rows: lease to a consumer, hold for the service, park, rewrite a column, release. `owner` is the service that writes the row.
impl PlatformTable<'_> {
    /// Leases the first free row to `consumer` under `key`. `Full` when none is free, `Exists` when a leased or held row has the key.
    pub fn add(
        &mut self,
        w: &mut impl RowWriter,
        owner: PackageId,
        consumer: PackageId,
        key: u32,
        bytes: &[u8],
    ) -> Result<RowId, TableError> {
        let i = self.free_row(key)?;
        self.write(w, i, bytes)?;
        self.rows[i] = Row::leased(code(owner), code(consumer), key);
        Ok(RowId(self.desc.first() + i as u16))
    }

    /// Leases row `at`, which is free or held by `owner`: a held row is taken over, its bytes replaced with no vacant state between. `Busy` otherwise, `Exists` when another row
    /// has the key.
    pub fn add_at(
        &mut self,
        w: &mut impl RowWriter,
        owner: PackageId,
        at: RowId,
        consumer: PackageId,
        key: u32,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        let r = &self.rows[i];
        let takeable = r.state() == RowState::Free
            || (r.state() == RowState::Held && r.owner() == code(owner));
        if !takeable {
            return Err(TableError::Busy);
        }
        self.refuse_key(key, Some(i))?;
        self.write(w, i, bytes)?;
        self.rows[i] = Row::leased(code(owner), code(consumer), key);
        Ok(())
    }

    /// Makes free row `at` a held row: a number kept for `key` with `bytes` in it and no consumer. Consumer removal does not vacate it.
    pub fn hold(
        &mut self,
        w: &mut impl RowWriter,
        owner: PackageId,
        at: RowId,
        key: u32,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        if self.rows[i].state() != RowState::Free {
            return Err(TableError::Busy);
        }
        self.refuse_key(key, None)?;
        self.write(w, i, bytes)?;
        self.rows[i] = Row::held(code(owner), key);
        Ok(())
    }

    /// [`hold`](PlatformTable::hold) on the first free row, for a table with no saved numbers.
    pub fn hold_free(
        &mut self,
        w: &mut impl RowWriter,
        owner: PackageId,
        key: u32,
        bytes: &[u8],
    ) -> Result<RowId, TableError> {
        let i = self.free_row(key)?;
        self.write(w, i, bytes)?;
        self.rows[i] = Row::held(code(owner), key);
        Ok(RowId(self.desc.first() + i as u16))
    }

    /// Turns the leased row `at` into a held row with `bytes` (the service's own), at once: the consumer leaves the row, and a later `vacate_consumer` leaves it alone.
    pub fn park(
        &mut self,
        w: &mut impl RowWriter,
        at: RowId,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        if self.rows[i].state() != RowState::Leased {
            return Err(TableError::NotLive);
        }
        self.write(w, i, bytes)?;
        self.rows[i].park();
        Ok(())
    }

    /// Rewrites one column of a leased or held row.
    pub fn put(
        &mut self,
        w: &mut impl RowWriter,
        at: RowId,
        column: u8,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        if !self.rows[i].live() {
            return Err(TableError::NotLive);
        }
        if column >= self.desc.columns() {
            return Err(TableError::Column);
        }
        if bytes.len() != self.desc.stride(column) as usize {
            return Err(TableError::Size);
        }
        w.fill(&self.desc, i as u16, column, bytes)
    }

    /// Vacates a leased or held row; it is free at once (the service is alive, so what a reader still holds stays valid).
    pub fn release(&mut self, w: &mut impl RowWriter, at: RowId) -> Result<(), TableError> {
        let i = self.index(at)?;
        if !self.rows[i].live() {
            return Err(TableError::NotLive);
        }
        w.vacate(&self.desc, i as u16);
        self.rows[i] = Row::FREE;
        Ok(())
    }

    /// The first free row, for `key`.
    fn free_row(&self, key: u32) -> Result<usize, TableError> {
        self.refuse_key(key, None)?;
        self.rows()
            .iter()
            .position(|r| r.state() == RowState::Free)
            .ok_or(TableError::Full)
    }

    /// `Exists` when a leased or held row other than `except` has `key`.
    fn refuse_key(&self, key: u32, except: Option<usize>) -> Result<(), TableError> {
        let taken = self
            .rows()
            .iter()
            .enumerate()
            .any(|(i, r)| Some(i) != except && r.live() && r.key() == key);
        if taken {
            Err(TableError::Exists)
        } else {
            Ok(())
        }
    }

    /// Writes a whole row (the writer's `fill_row`: content first, the publishing column last).
    fn write(&self, w: &mut impl RowWriter, i: usize, bytes: &[u8]) -> Result<(), TableError> {
        w.fill_row(&self.desc, i as u16, bytes)
    }
}
