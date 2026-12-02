//! The platform tables in the system package (docs/plans/extensibility.md, sections 3 and 4): the real [`RowWriter`](dkrt_tables::RowWriter) and
//! [`ReaderClock`](dkrt_tables::ReaderClock) behind the pure `dkrt-tables`, the owner of the image's tables, and the module-range check of a row word. One file per concept:
//!
//! - `masked_rows`: [`MaskedRows`], the real row writer: masked writes, fill = content then publish last, vacate = unpublish first then clear.
//! - `be_mem` (tests): [`BeMem`], a big-endian byte memory the host tests of the tables run over.
//! - `column_mem`: [`ColumnMem`], where one column of a table lies and what its vacant value is (the flashed `dk_table_column`).
//! - `irq_mask`: [`IrqMask`], the interrupt mask a table that interrupt code reads is written under.
//! - `module_memory`: [`ModuleMemory`], whether a word points into a loaded module (T5), and the resident table's ranges.
//! - `image_tables`: reading the image's descriptors (the `tables` entry of the info table) into [`ImageTable`]s, and the boot step that starts the tables of the run.
//! - `ui_passes`: [`UiPasses`], the reader clock: UI passes since boot.
//! - `rt_tables`: [`RtTables`], the tables of this run (`ServiceTables` over `MaskedRows` and `UiPasses`) behind the `CoreApi::table*` verbs and the lifecycle's taking verbs.
#[cfg(test)]
mod be_mem;
mod column_mem;
mod image_tables;
mod irq_mask;
mod masked_rows;
mod module_memory;
mod rt_tables;
mod ui_passes;

#[cfg(test)]
pub(crate) use be_mem::BeMem;
#[cfg(test)]
pub(crate) use column_mem::ColumnMem;
#[cfg(test)]
pub(crate) use column_mem::NO_ROW;
pub(crate) use image_tables::boot;
#[cfg(test)]
pub(crate) use image_tables::read as read_image;
pub(crate) use irq_mask::IrqMask;
pub(crate) use masked_rows::MaskedRows;
pub(crate) use module_memory::{ModuleMemory, ResidentModules};
#[cfg(test)]
pub(crate) use rt_tables::assemble;
#[cfg(test)]
pub(crate) use rt_tables::stop as testing_stop;
#[cfg(test)]
pub(crate) use rt_tables::tests as testing;
#[cfg(test)]
pub(crate) use rt_tables::ImageTable;
pub(crate) use rt_tables::{get, start, RtTables};
pub(crate) use ui_passes::UiPasses;
