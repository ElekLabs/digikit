//! The effect rows of the DSP loader: what the DSP is told for each row (`DspRows`), the checks. Who holds a row is `Effects`.
mod check;
mod dsp_rows;
mod publish;
#[cfg(test)]
mod table_check_tests;
use crate::image::{dyndsp, dynfx, fx_forget, fx_free_rows, fxiw};
pub(crate) use check::*;
pub use dsp_rows::DspRows;
