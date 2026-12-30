//! The result of one case of a module's own test file. It passes, fails or is not judged by itself and belongs to no
//! level.

use serde::{Deserialize, Serialize};

use super::{
    collapse, expectation::Expectations, judge, measurement::Measurement, outcome::Status, text,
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
}

impl TestResult {
    /// The status and notes of a case with bounds, from what was measured for it.
    pub(crate) fn bounded(
        module: &str,
        measurements: &[Measurement],
        expectations: &Expectations,
    ) -> (Status, Vec<String>) {
        let outcomes: Vec<_> = collapse(judge(module, measurements, expectations))
            .into_iter()
            .map(|candidate| candidate.outcome)
            .filter(|outcome| outcome.level.is_some())
            .collect();
        let count = |status| outcomes.iter().filter(|o| o.status == status).count();
        let status = if count(Status::Fail) > 0 {
            Status::Fail
        } else {
            verdict::unfailed(count(Status::Pass), count(Status::NotJudged), true)
        };
        let notes = outcomes
            .iter()
            .filter(|o| matches!(o.status, Status::Fail | Status::NotJudged))
            .map(text::finding)
            .collect();
        (status, notes)
    }
}
