//! The result of one case of a module's own test file. It passes, fails or is not judged by itself and belongs to no
//! level.

use serde::{Deserialize, Serialize};

use super::{
    expectation::Expectations, judge::judged, measurement::Measurement, outcome::Status, text,
    verdict,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestResult {
    /// The name of the test, and of the case in it.
    pub(crate) test: String,
    pub(crate) name: String,
    pub(crate) device: String,
    /// `Pass`, `Fail` or `NotJudged`.
    pub(crate) status: Status,
    /// Why it failed or was not judged.
    pub(crate) notes: Vec<String>,
    /// A `check()` case: it judges what the baseline measures, so without a baseline it stays unjudged.
    #[serde(skip)]
    pub(crate) needs_baseline: bool,
}

impl TestResult {
    /// The status and notes of a case with bounds, from what was measured for it: it passes only when every bound passes.
    /// `on` as in [`judged`].
    pub(crate) fn bounded(
        module: &str,
        measurements: &[Measurement],
        expectations: &Expectations,
        on: Option<&str>,
    ) -> (Status, Vec<String>) {
        let outcomes: Vec<_> = judged(module, measurements, expectations, on)
            .into_iter()
            .map(|candidate| candidate.outcome)
            .filter(|outcome| outcome.level.is_some())
            .collect();
        let count = |status| outcomes.iter().filter(|o| o.status == status).count();
        let passed = count(Status::Pass);
        let status = if count(Status::Fail) > 0 {
            Status::Fail
        } else {
            verdict::unfailed(passed, outcomes.len() - passed, true)
        };
        let notes = outcomes
            .iter()
            .filter(|o| o.status != Status::Pass)
            .map(text::finding)
            .collect();
        (status, notes)
    }
}
