//! The effect rows of the DSP loader: what the DSP is told for each row (`DspRows`), the checks, and the image's effect table (`dynfx`). Who holds a row is `Effects`.
mod check;
mod dsp_rows;
mod dynfx;
mod publish;
#[cfg(test)]
mod table_check_tests;
pub(crate) use check::*;
pub use dsp_rows::DspRows;
pub use dynfx::*;
