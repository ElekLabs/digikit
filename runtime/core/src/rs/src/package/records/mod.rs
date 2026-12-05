//! The loader's records: one per loaded file, `REC_MAX` of them. Records below `PROVIDER_BASE` are the module records of the resident table `DKRT_STATE.modules` (their layout and
//! the tables the proof tools read stay as they are); the records after them are the provider files' (R12-3), kept in `DKRT_PROVIDERS`, a symbol of the patch plan beside `DKRT_STATE`, so host tools read them with the same layout.
//! Only the loader writes them. Provider records have no menu and no runtime-version cell: those tables stay `PROVIDER_BASE` long.
//!
//! A module also has a `ModuleRecord` of the package's own state, at the tail of its arena block (`RecordBlock`), found by number through the `ModuleIndex`. A selected module that did not load at boot has an image-less record (`RecordBlock::imageless`) that keeps its `Refusal`; a later load into its slot replaces it.

mod module_index;
mod module_record;
mod provider_cells;
mod record_block;
mod refusal;
mod resident_cells;
#[cfg(test)]
mod test_blocks;

pub use dkrt_abi::REC_MAX;
pub(crate) use module_index::index;
pub(crate) use module_record::ModuleRecord;
#[cfg(test)]
pub(crate) use provider_cells::reset as reset_providers;
pub(crate) use provider_cells::{hash, is_service_rec, set_hash, DKRT_PROVIDERS};
pub(crate) use record_block::RecordBlock;
pub(crate) use refusal::Refusal;
pub(crate) use resident_cells::{module, path, set_menu, set_runtime};
#[cfg(test)]
pub(crate) use test_blocks::{enroll_host_block, reset};
