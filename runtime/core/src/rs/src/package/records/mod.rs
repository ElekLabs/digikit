//! The loader's records: one per loaded file, `REC_MAX` of them. Records below `PROVIDER_BASE` are the module records, each the `ModuleEntry` of the resident core and the package's own
//! state behind it (`ModuleRecord`), at the tail of the module's arena block (`RecordBlock`) and found by number through the `ModuleIndex`, which is the resident's `DKRT_INDEX`. The
//! records after them are the provider files' (R12-3), kept in `DKRT_PROVIDERS`, a symbol of the patch plan, so host tools read them with the `Module` layout. Only the loader writes
//! them. A module that is not loaded (unloaded, failed or refused) keeps a small image-less record (`RecordBlock::imageless`) whose entry holds its row; a later load into its slot
//! replaces it.

mod load_generation;
mod module_index;
mod module_record;
mod provider_cells;
mod record_block;
mod record_lookup;
mod refusal;
#[cfg(test)]
mod test_blocks;

pub use dkrt_abi::REC_MAX;
pub(crate) use load_generation::{bump as bump_load_generation, of as load_generation};
pub(crate) use module_index::index;
#[cfg(test)]
pub(crate) use module_index::ModuleIndex;
pub(crate) use module_record::ModuleRecord;
#[cfg(test)]
pub(crate) use provider_cells::reset as reset_providers;
pub(crate) use provider_cells::{hash, is_service_rec, set_hash, DKRT_PROVIDERS};
pub(crate) use record_block::RecordBlock;
pub(crate) use record_lookup::{
    is_loaded, menus_held, module, module_mut, path, path_mut, provider_cells, runtime,
};
pub(crate) use refusal::Refusal;
#[cfg(test)]
pub(crate) use test_blocks::{enroll_host_block, reset, test_module};
