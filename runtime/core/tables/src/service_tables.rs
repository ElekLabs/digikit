use crate::{PlatformTables, Quiet, ReaderClock, RowWriter};
use dkrt_abi::package::PackageId;

mod call;
mod verbs;

pub use call::TableCall;

/// The tables of the image as the runtime drives them: the service-facing verbs behind `CoreApi::table*` (`verbs.rs`) and the lifecycle's taking verbs. It owns the tables, the
/// [`RowWriter`] (real: `MaskedRows`; test: `FakeRows`) and the [`ReaderClock`] (real: `ui_passes`; test: `FakeClock`) and remembers which provider is starting, because a handle is
/// issued only then (`open`, inside `start_in`). Every verb runs in the UI task.
///
/// - Filling: `open`, `info`, `add`, `add_at`, `hold`, `hold_free`, `park`, `put`, `release`, `row`, `consumer` (the handle names the table and the service that wrote the row).
/// - Taking: `vacate`, `sweep`, `quiet`, `abandon`, `report` (see [`PlatformTables`]).
pub struct ServiceTables<'a, W: RowWriter, K: ReaderClock> {
    tables: PlatformTables<'a>,
    writer: W,
    clock: K,
    starting: Option<PackageId>,
}

impl<'a, W: RowWriter, K: ReaderClock> ServiceTables<'a, W, K> {
    pub fn new(tables: PlatformTables<'a>, writer: W, clock: K) -> Self {
        ServiceTables {
            tables,
            writer,
            clock,
            starting: None,
        }
    }

    /// `p` starts (its `start_in` runs): `open` answers for it until [`end_start`](Self::end_start).
    pub fn begin_start(&mut self, p: PackageId) {
        self.starting = Some(p);
    }

    pub fn end_start(&mut self) {
        self.starting = None;
    }

    /// The package that is starting.
    pub fn starting(&self) -> Option<PackageId> {
        self.starting
    }

    /// The package `p` stops. A module's rows are vacated and free at once (`vacate_consumer`); a service's rows hold vacant values and wait out the table's grace
    /// (`remove_owner`). `service` says which. Returns the rows vacated. Idempotent.
    pub fn vacate(&mut self, p: PackageId, service: bool) -> u32 {
        if service {
            self.tables.remove_owner(&mut self.writer, &self.clock, p)
        } else {
            self.tables.vacate_consumer(&mut self.writer, p)
        }
    }

    /// One UI pass: the retiring rows of every table that are idle become free. Returns the rows freed.
    pub fn sweep(&mut self) -> u32 {
        self.tables.sweep(&mut self.writer, &self.clock)
    }

    /// Whether the rows `p` wrote are idle in every table.
    pub fn quiet(&self, p: PackageId) -> Quiet {
        self.tables.quiet(p)
    }

    /// `p` is gone with stuck rows: forget it in every table.
    pub fn abandon(&mut self, p: PackageId) -> u32 {
        self.tables.abandon(p)
    }

    pub fn tables(&self) -> &PlatformTables<'a> {
        &self.tables
    }

    pub fn writer(&self) -> &W {
        &self.writer
    }

    pub fn writer_mut(&mut self) -> &mut W {
        &mut self.writer
    }

    pub fn clock(&self) -> &K {
        &self.clock
    }
}
