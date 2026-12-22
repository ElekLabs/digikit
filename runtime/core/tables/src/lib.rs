//! The platform tables (docs/plans/extensibility.md, section 3): one owner per table of fixed-size rows that the firmware reads, and the rules for
//! writing, vacating and reusing a row. Pure: no allocation, no firmware address, no I/O. The memory is written through a [`RowWriter`] and the
//! readers are observed through a [`ReaderClock`]; the runtime provides the real ones, `dkrt-test-support` the fakes (`FakeRows`).
//!
//! - [`PlatformTable`]: the rows of one table and their states (`Free`, `Leased`, `Held`, `Retiring`, `Stuck`), over the image's row-state block ([`Row`]).
//! - [`PlatformTables`]: every table of the image, found by name hash.
//! - [`TableDesc`]: what the platform flashed for a table (name, rows, columns, reader classes, flags, grace).
//! - [`ServiceTables`]: the tables with the writer and the clock, the verbs behind `CoreApi::table*` and the lifecycle's taking verbs; [`TableHandle`] names a table for the service that opened it.
//! - [`Quiet`]: whether the rows a service wrote are idle, so its memory may be freed.
#![deny(clippy::fn_to_numeric_cast_any)]
#![no_std]

mod platform_table;
mod platform_tables;
mod quiet;
mod reader_clock;
mod readers;
mod row;
mod row_id;
mod row_writer;
mod service_tables;
mod table_desc;
mod table_error;
mod table_handle;
mod table_report;

pub use platform_table::PlatformTable;
pub use platform_tables::PlatformTables;
pub use quiet::Quiet;
pub use reader_clock::ReaderClock;
pub use readers::Readers;
pub use row::{Row, ROW_BYTES};
pub use row_id::RowId;
pub use row_writer::{fill_backwards, RowWriter};
pub use service_tables::{ServiceTables, TableCall};
pub use table_desc::TableDesc;
pub use table_error::TableError;
pub use table_handle::TableHandle;
pub use table_report::TableReport;

/// Most tables of one image.
pub const TABLES_MAX: usize = 12;
/// Most columns of one table (`machine_types` has eight).
pub const COLUMNS_MAX: usize = 8;
/// UI passes a retiring row may stay unsettled before it is stuck (the value of the menus' retire, `menu_owners.h`).
pub const STUCK_POLLS: u16 = 4096;
