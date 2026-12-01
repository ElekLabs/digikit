use crate::row::{Row, RowState};
use crate::{
    Quiet, ReaderClock, RowId, RowWriter, TableDesc, TableError, TableReport, ROWS_MAX, STUCK_POLLS,
};
use dkrt_abi::package::PackageId;

/// One platform table: the rows of one firmware table, who leases or holds each, and when a vacated row may be used again. Filling verbs: add, add_at, hold, hold_free, park, put, release. Taking verbs: vacate_consumer, vacate_holder, sweep, quiet, abandon. A table has one holder, the service that fills it; consumers are the modules whose rows the holder leases.
///
/// 1. Vacate replaces every column of the row at once.
/// 2. A row is not reused until it is idle for every reader class of the table.
/// 3. Numbers are the holder's policy: the table never renumbers.
/// 4. A parked row keeps its leaving consumer until idle.
pub struct PlatformTable {
    desc: TableDesc,
    holder: Option<PackageId>,
    rows: [Row; ROWS_MAX],
}

/// The coding of a package in a row: its id plus one, so 0 is nobody.
pub(crate) fn code(p: PackageId) -> u8 {
    p.0.saturating_add(1)
}

impl PlatformTable {
    /// The table of `desc`, every row free and nobody holding it.
    pub fn bind(desc: TableDesc) -> PlatformTable {
        PlatformTable {
            desc,
            holder: None,
            rows: [Row::FREE; ROWS_MAX],
        }
    }

    /// Makes `holder` the one provider that fills the table. `Held` when another provider has it.
    pub fn open(&mut self, holder: PackageId) -> Result<(), TableError> {
        match self.holder {
            Some(h) if h != holder => Err(TableError::Held),
            _ => {
                self.holder = Some(holder);
                Ok(())
            }
        }
    }

    pub fn desc(&self) -> &TableDesc {
        &self.desc
    }

    pub fn holder(&self) -> Option<PackageId> {
        self.holder
    }

    /// The row of a live (leased or held) key.
    pub fn row_of(&self, key: u32) -> Option<RowId> {
        self.rows[..self.desc.capacity() as usize]
            .iter()
            .position(|r| matches!(r.state, RowState::Leased | RowState::Held) && r.key == key)
            .map(|i| RowId(self.desc.first() + i as u16))
    }

    /// The consumer of a row as the row codes it (package id plus one; 0: free, held, or not in the table). One byte, so any task may read it.
    pub fn consumer_of(&self, at: RowId) -> u8 {
        self.index(at).map_or(0, |i| self.rows[i].consumer)
    }

    /// The place of `at` in the table.
    pub(crate) fn index(&self, at: RowId) -> Result<usize, TableError> {
        let i =
            at.0.checked_sub(self.desc.first())
                .ok_or(TableError::Range)? as usize;
        if i < self.desc.capacity() as usize {
            Ok(i)
        } else {
            Err(TableError::Range)
        }
    }

    pub(crate) fn require_open(&self) -> Result<(), TableError> {
        self.holder.map(|_| ()).ok_or(TableError::NotOpen)
    }

    fn rows(&self) -> &[Row] {
        &self.rows[..self.desc.capacity() as usize]
    }
}

// Filling rows: lease to a consumer, hold for the service, park, rewrite a column, release.
impl PlatformTable {
    /// Leases the first free row to `consumer` under `key`. `Full` when none is free, `Exists` when a leased or held row has the key.
    pub fn add(
        &mut self,
        w: &mut impl RowWriter,
        consumer: PackageId,
        key: u32,
        bytes: &[u8],
    ) -> Result<RowId, TableError> {
        let i = self.free_row(key)?;
        self.write(w, i, bytes)?;
        self.rows[i].state = RowState::Leased;
        self.rows[i].consumer = code(consumer);
        self.rows[i].key = key;
        Ok(RowId(self.desc.first() + i as u16))
    }

    /// Leases row `at`, which is free or held by the service: a held row is taken over, its bytes replaced with no vacant state between. `Busy` otherwise, `Waiting` while a parked consumer has not left the row, `Exists`
    /// when another row has the key.
    pub fn add_at(
        &mut self,
        w: &mut impl RowWriter,
        at: RowId,
        consumer: PackageId,
        key: u32,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        self.require_open()?;
        if !matches!(self.rows[i].state, RowState::Free | RowState::Held) {
            return Err(TableError::Busy);
        }
        if self.rows[i].waiting() {
            return Err(TableError::Waiting);
        }
        self.refuse_key(key, Some(i))?;
        self.write(w, i, bytes)?;
        self.rows[i].state = RowState::Leased;
        self.rows[i].consumer = code(consumer);
        self.rows[i].key = key;
        Ok(())
    }

    /// Makes free row `at` a held row: a number kept for `key` with `bytes` in it and no consumer. Consumer removal does not vacate it.
    pub fn hold(
        &mut self,
        w: &mut impl RowWriter,
        at: RowId,
        key: u32,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        self.require_open()?;
        if self.rows[i].state != RowState::Free {
            return Err(TableError::Busy);
        }
        self.refuse_key(key, None)?;
        self.write(w, i, bytes)?;
        self.rows[i] = Row {
            state: RowState::Held,
            key,
            ..Row::FREE
        };
        Ok(())
    }

    /// [`hold`](PlatformTable::hold) on the first free row, for a table with no saved numbers.
    pub fn hold_free(
        &mut self,
        w: &mut impl RowWriter,
        key: u32,
        bytes: &[u8],
    ) -> Result<RowId, TableError> {
        let i = self.free_row(key)?;
        self.write(w, i, bytes)?;
        self.rows[i] = Row {
            state: RowState::Held,
            key,
            ..Row::FREE
        };
        Ok(RowId(self.desc.first() + i as u16))
    }

    /// Turns the leased row `at` into a held row with `bytes` (the service's own): a new reader sees them at once. The consumer stays on the row as the leaving consumer until the row is
    /// idle, so [`quiet`](PlatformTable::quiet) of that package waits and its memory is not freed while a task may still hold a pointer from before.
    pub fn park(
        &mut self,
        w: &mut impl RowWriter,
        at: RowId,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let i = self.index(at)?;
        self.require_open()?;
        if self.rows[i].state != RowState::Leased {
            return Err(TableError::NotLive);
        }
        self.write(w, i, bytes)?;
        let row = &mut self.rows[i];
        row.state = RowState::Held;
        row.leaving = row.consumer;
        row.consumer = 0;
        row.polls = 0;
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
        self.require_open()?;
        if !matches!(self.rows[i].state, RowState::Leased | RowState::Held) {
            return Err(TableError::NotLive);
        }
        if column >= self.desc.columns() {
            return Err(TableError::Column);
        }
        if bytes.len() != self.desc.stride(column) as usize {
            return Err(TableError::Size);
        }
        w.fill(&self.desc, i as u16, column, bytes)
            .map_err(|_| TableError::Write)
    }

    /// Vacates a leased or held row; it is free again when idle ([`sweep`](PlatformTable::sweep)).
    pub fn release(&mut self, w: &mut impl RowWriter, at: RowId) -> Result<(), TableError> {
        let i = self.index(at)?;
        self.require_open()?;
        if !matches!(self.rows[i].state, RowState::Leased | RowState::Held) {
            return Err(TableError::NotLive);
        }
        self.retire(w, i, 0);
        Ok(())
    }

    /// The first free row, for `key`.
    fn free_row(&self, key: u32) -> Result<usize, TableError> {
        self.require_open()?;
        self.refuse_key(key, None)?;
        self.rows()
            .iter()
            .position(|r| r.state == RowState::Free)
            .ok_or(TableError::Full)
    }

    /// `Exists` when a leased or held row other than `except` has `key`.
    fn refuse_key(&self, key: u32, except: Option<usize>) -> Result<(), TableError> {
        let taken = self.rows().iter().enumerate().any(|(i, r)| {
            Some(i) != except
                && matches!(r.state, RowState::Leased | RowState::Held)
                && r.key == key
        });
        if taken {
            Err(TableError::Exists)
        } else {
            Ok(())
        }
    }

    /// Writes a whole row from its columns' bytes one after the other, the last column first (the first column publishes the row).
    fn write(&self, w: &mut impl RowWriter, i: usize, bytes: &[u8]) -> Result<(), TableError> {
        if bytes.len() != self.desc.row_bytes() {
            return Err(TableError::Size);
        }
        let mut end = bytes.len();
        for c in (0..self.desc.columns()).rev() {
            let start = end - self.desc.stride(c) as usize;
            w.fill(&self.desc, i as u16, c, &bytes[start..end])
                .map_err(|_| TableError::Write)?;
            end = start;
        }
        Ok(())
    }
}

// Taking rows away: vacate, sweep when the readers are idle, wait for a package's rows.
impl PlatformTable {
    /// Vacates every row `c` leases (its readers see the vacant value at once); the rows wait for the readers (`Retiring`) with `c` as the leaving consumer. Held rows stay.
    /// Returns the rows vacated. Idempotent.
    pub fn vacate_consumer(&mut self, w: &mut impl RowWriter, c: PackageId) -> u32 {
        let mut n = 0;
        for i in 0..self.desc.capacity() as usize {
            let r = &self.rows[i];
            if r.state == RowState::Leased && r.consumer == code(c) {
                self.retire(w, i, code(c));
                n += 1;
            }
        }
        n
    }

    /// Vacates every leased and held row (the holder stops) and ends the holding. A held row names the holder as leaving, a leased row its consumer. Returns the rows vacated.
    pub fn vacate_holder(&mut self, w: &mut impl RowWriter) -> u32 {
        let Some(holder) = self.holder.take() else {
            return 0;
        };
        let mut n = 0;
        for i in 0..self.desc.capacity() as usize {
            let r = self.rows[i];
            match r.state {
                RowState::Leased => self.retire(w, i, r.consumer),
                RowState::Held => self.retire(w, i, code(holder)),
                _ => continue,
            }
            n += 1;
        }
        n
    }

    /// One pass: a vacated row that is idle becomes free; a parked or taken-over row that is idle forgets its leaving consumer; a row that is not idle counts a poll, and a
    /// vacated one is stuck after [`STUCK_POLLS`]. Idle means the writer has settled the vacate and, for a table a task below the UI task reads, every task is parked.
    /// Returns the rows freed.
    pub fn sweep(&mut self, w: &mut impl RowWriter, clock: &impl ReaderClock) -> u32 {
        let mut freed = 0;
        for i in 0..self.desc.capacity() as usize {
            if !self.rows[i].waiting() || self.rows[i].state == RowState::Stuck {
                continue;
            }
            let idle = w.settled(&self.desc, i as u16)
                && (!self.desc.readers().has_task() || clock.tasks_parked());
            let r = &mut self.rows[i];
            if idle {
                if r.state == RowState::Retiring {
                    *r = Row::FREE;
                    freed += 1;
                } else {
                    r.leaving = 0;
                    r.polls = 0;
                }
            } else {
                r.polls = r.polls.saturating_add(1).min(STUCK_POLLS);
                if r.polls >= STUCK_POLLS && r.state == RowState::Retiring {
                    r.state = RowState::Stuck;
                }
            }
        }
        freed
    }

    /// Whether the rows `p` left are idle: `Wait` while a row still names it and may become idle, `Stuck` when every such row waited the whole bound, `Yes` when none names it.
    pub fn quiet(&self, p: PackageId) -> Quiet {
        let mut stuck = false;
        for r in self.rows().iter().filter(|r| r.leaving == code(p)) {
            if !r.stuck() {
                return Quiet::Wait;
            }
            stuck = true;
        }
        if stuck {
            Quiet::Stuck
        } else {
            Quiet::Yes
        }
    }

    /// `p` is gone with rows that never became idle: forget it as the leaving package of every row, so its id can be used again (a stuck row stays stuck). Returns the rows it named.
    pub fn abandon(&mut self, p: PackageId) -> u32 {
        let mut n = 0;
        for r in self.rows[..self.desc.capacity() as usize].iter_mut() {
            if r.leaving == code(p) {
                r.leaving = 0;
                if r.state != RowState::Stuck {
                    r.polls = 0;
                }
                n += 1;
            }
        }
        n
    }

    pub fn report(&self) -> TableReport {
        let count = |f: fn(&Row) -> bool| self.rows().iter().filter(|r| f(r)).count() as u16;
        TableReport {
            name: self.desc.name(),
            capacity: self.desc.capacity(),
            leased: count(|r| r.state == RowState::Leased),
            held: count(|r| r.state == RowState::Held),
            retiring: count(|r| r.state == RowState::Retiring),
            stuck: count(|r| r.state == RowState::Stuck),
        }
    }

    /// Vacates row `i` and leaves it waiting for the readers, naming `leaving` (a package code, 0 none; a leaving name already on the row stays).
    fn retire(&mut self, w: &mut impl RowWriter, i: usize, leaving: u8) {
        w.vacate(&self.desc, i as u16);
        let r = &mut self.rows[i];
        let leaving = if r.leaving != 0 { r.leaving } else { leaving };
        *r = Row {
            state: RowState::Retiring,
            leaving,
            ..Row::FREE
        };
    }
}
