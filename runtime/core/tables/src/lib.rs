//! The platform tables (docs/plans/extensibility.md, section 3): one owner per table of fixed-size rows that the firmware reads, and the rules for
//! writing, vacating and reusing a row. Pure: no allocation, no firmware address, no I/O. The memory is written through a [`RowWriter`] and the
//! readers are observed through a [`ReaderClock`]; the runtime provides the real ones, `dkrt-test-support` the fakes (`FakeRows`).
//!
//! - [`PlatformTable`]: the rows of one table and their states (`Free`, `Leased`, `Held`, `Retiring`, `Stuck`).
//! - [`PlatformTables`]: every table of the image, found by name hash.
//! - [`TableDesc`]: what the platform flashed for a table (name, rows, columns, reader classes).
//! - [`Quiet`]: whether a package's rows are idle, so its memory may be freed.
#![no_std]

mod platform_table;
mod platform_tables;
mod quiet;
mod reader_clock;
mod readers;
mod row;
mod row_id;
mod row_writer;
mod table_desc;
mod table_error;
mod table_report;

pub use platform_table::PlatformTable;
pub use platform_tables::PlatformTables;
pub use quiet::Quiet;
pub use reader_clock::ReaderClock;
pub use readers::Readers;
pub use row_id::RowId;
pub use row_writer::RowWriter;
pub use table_desc::TableDesc;
pub use table_error::TableError;
pub use table_report::TableReport;

/// Most rows of one table.
pub const ROWS_MAX: usize = 32;
/// Most tables of one image.
pub const TABLES_MAX: usize = 12;
/// Most columns of one table (`machine_types` has eight).
pub const COLUMNS_MAX: usize = 8;
/// Sweeps a row may stay non-idle before it is stuck (the value of the menus' retire, `menu_owners.h`).
pub const STUCK_POLLS: u16 = 4096;
