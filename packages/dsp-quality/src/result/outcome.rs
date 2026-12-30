//! A measurement judged by an expectation.

use serde::{Deserialize, Serialize};

use super::{level::Level, measurement::Test};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Status {
    Pass,
    Fail,
    NotJudged,
    /// A case that the device cannot run; the case says why.
    NotRun,
    Stepped,
    Pitch,
    Exempt,
    NotDeclared,
    /// A measured value that nothing is expected of.
    Info,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Outcome {
    pub(crate) test: Test,
    pub(crate) check: String,
    pub(crate) knob: Option<String>,
    /// The id of the expectation, and its level; none for [`Status::Info`].
    pub(crate) expectation: Option<String>,
    pub(crate) level: Option<Level>,
    pub(crate) status: Status,
    /// With its unit; for a check that was not judged or is exempt, the reason.
    pub(crate) value: String,
    pub(crate) limit: Option<String>,
    /// How far past the bound, in the unit of the value; orders the failures.
    pub(crate) over: f64,
    pub(crate) detail: String,
    /// The plot of this failure in the report.
    pub(crate) plot: Option<String>,
    /// The bound of the limit waits for a decision.
    pub(crate) provisional: bool,
    /// No stock measurement stands behind the bound for this knob.
    pub(crate) no_reference: bool,
}

/// An outcome with its device and the index of the measurement that it judges; no index for a bound that has none.
#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub(crate) outcome: Outcome,
    pub(crate) source: Option<usize>,
    pub(crate) device: String,
}
