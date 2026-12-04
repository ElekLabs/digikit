//! The loader's records: one per loaded file, `REC_MAX` of them. Records below `PROVIDER_BASE` are the module records of `DKRT_STATE.modules` (their layout and
//! the tables the proof tools read stay as they are); the records after them are the provider files' (R12-3), kept in `DKRT_PROVIDERS`, a symbol of the patch plan beside `DKRT_STATE`, so host tools read them with the same layout.
//! Only the loader writes them. Provider records have no menu and no runtime-version cell: those tables stay `PROVIDER_BASE` long.

mod provider_cells;
mod resident_cells;

pub use dkrt_abi::REC_MAX;
#[cfg(test)]
pub(crate) use provider_cells::reset;
pub(crate) use provider_cells::{hash, is_service_rec, set_hash, DKRT_PROVIDERS};
pub(crate) use resident_cells::{module, path, set_menu, set_runtime};
