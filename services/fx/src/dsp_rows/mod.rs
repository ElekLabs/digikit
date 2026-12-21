//! The effect rows of the DSP loader: the chain rows, their owners and what the DSP is told for each (`DspRows`, in functions for now), the checks, and the static `DKRT_FROWS` the DSP link reads.
mod check;
mod dsp_rows;
pub mod fx_rows;
mod publish;
#[cfg(test)]
mod table_check_tests;
pub(crate) use check::*;
pub use dsp_rows::*;
pub use fx_rows::{bytes, frows, reset, FxRows, DKRT_FROWS};
pub(crate) use publish::*;
