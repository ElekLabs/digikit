//! The firmware functions of a parameter call that the resident core passes on.
use super::table;
use dkrt_abi::resident::ParameterFns;

#[inline(always)]
pub(crate) fn fns() -> &'static ParameterFns {
    &table().parameters
}
