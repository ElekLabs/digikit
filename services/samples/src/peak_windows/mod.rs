//! The waveform a page asks for: the question, the window that answers it and the job that folds it.
mod peak_job;
// the folder is the concept and this file its owner, as the design names them
#[allow(clippy::module_inception)]
mod peak_windows;
pub mod window_ask;

pub use peak_job::{PeakJob, PeakJobs};
pub(crate) use peak_windows::PeakWindows;
