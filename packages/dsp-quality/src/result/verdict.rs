//! The verdict of the four levels, from the outcomes.

use serde::{Deserialize, Serialize};

use super::{
    expectation::Expectations,
    level::Level,
    outcome::{Outcome, Status},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LevelVerdict {
    pub(crate) level: Level,
    pub(crate) status: Status,
    pub(crate) failures: usize,
    pub(crate) passed: usize,
    pub(crate) not_judged: usize,
    pub(crate) provisional: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Verdict {
    pub(crate) levels: Vec<LevelVerdict>,
    /// The highest level that it and all levels under it pass.
    pub(crate) reached: Option<Level>,
}

impl Verdict {
    /// A level fails with one failure. It passes only when every check that applies was judged and passed and every device
    /// ran (`complete`): what was not judged is never a pass. A level with no expectation and no outcome is not declared.
    pub(crate) fn of(outcomes: &[Outcome], expectations: &Expectations, complete: bool) -> Self {
        let levels: Vec<LevelVerdict> = Level::ALL
            .into_iter()
            .map(|level| {
                let count = |status| {
                    outcomes
                        .iter()
                        .filter(|o| o.level == Some(level) && o.status == status)
                        .count()
                };
                let (failures, passed) = (count(Status::Fail), count(Status::Pass));
                let not_judged = count(Status::NotJudged);
                let measured = outcomes.iter().any(|o| o.level == Some(level));
                let declared = expectations.expectations.iter().any(|e| e.level == level);
                let status = if failures > 0 {
                    Status::Fail
                } else if !declared {
                    Status::NotDeclared
                } else if measured && not_judged == 0 && complete {
                    Status::Pass
                } else {
                    Status::NotJudged
                };
                LevelVerdict {
                    level,
                    status,
                    failures,
                    passed,
                    not_judged,
                    provisional: expectations.provisional(level),
                }
            })
            .collect();
        let reached = levels
            .iter()
            .take_while(|l| l.status == Status::Pass)
            .last()
            .map(|l| l.level);
        Self { levels, reached }
    }
}
