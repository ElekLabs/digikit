//! The result of a baseline run: data that every view and file format is made from. What was measured ([`Measurement`]) and
//! what is expected of it ([`Expectations`]) are both plain data; the outcomes and the verdict are a function of the two.

mod collapse;
mod expectation;
mod format;
mod judge;
mod level;
mod measurement;
mod module_test;
mod outcome;
mod plot;
mod reference;
mod report;
mod text;
mod verdict;

#[cfg(test)]
mod tests;

pub(crate) use expectation::{Exempt, Expectation, Expectations};
pub use format::{Format, Look, emit, read_set};
pub(crate) use judge::judged;
pub(crate) use level::Level;
pub(crate) use measurement::{Measurement, State, of_conformance, of_reading, of_row};
pub(crate) use module_test::TestResult;
pub(crate) use outcome::Status;
pub(crate) use plot::{Plot, fault_plot, sound_plot};
pub(crate) use reference::Reference;
pub use report::{Report, ReportSet};
pub use text::text;
pub(crate) use verdict::Verdict;
#[cfg(test)]
pub(crate) use {collapse::collapse, judge::judge};
