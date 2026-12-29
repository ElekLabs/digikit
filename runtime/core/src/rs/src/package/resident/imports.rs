//! The import rows the resident core serves to modules.
use super::table;
use dkrt_abi::resident::ImportRows;

#[inline(always)]
pub(crate) fn rows() -> &'static ImportRows {
    &table().imports
}
