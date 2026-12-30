//! The knob motion baseline: every declared knob of a module is moved while it sounds, and the faults the movement leaves in the
//! output are measured (`crate::measure`). It reports numbers and sets no limit.

mod course;
mod order;
mod path;
mod recording;
mod row;
mod run;

pub(crate) use course::Motion;
pub(crate) use order::{examples, grouped};
pub use path::ParameterPath;
pub(crate) use row::{Row, Verdict};
pub(crate) use run::{Plan, Take, run, take};

#[cfg(test)]
mod tests;
