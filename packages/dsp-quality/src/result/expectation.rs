//! What is expected of the measured values: bounds, their level and the exceptions, as the plans of a run state them.

use serde::{Deserialize, Serialize};

use super::{
    level::Level,
    measurement::{Measurement, Test},
};
use crate::{
    health::Check,
    plan::{Case, Expect, Measure, TestPlan},
};

/// A knob (or with no knob, a whole module) that the expectation does not apply to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Exempt {
    pub(crate) module: String,
    #[serde(default, rename = "parameter", skip_serializing_if = "Option::is_none")]
    pub(crate) knob: Option<String>,
    pub(crate) reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Expectation {
    pub(crate) id: String,
    pub(crate) test: Test,
    /// None: every check of the test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) check: Option<String>,
    pub(crate) level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) at_most: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) at_least: Option<f64>,
    /// The bound with its unit, as a view shows it.
    pub(crate) limit: String,
    /// The bound waits for a decision.
    #[serde(default)]
    pub(crate) provisional: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) exempt: Vec<Exempt>,
    /// A value whose share of the signal is at most this is too small a part of it to count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) min_share: Option<f64>,
    /// Knobs (by name, any case) with no stock measurement to set the bound against: sample positions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) no_reference: Vec<String>,
}

impl Expectation {
    /// How far `value` is past the bound; 0 or less when it holds.
    pub(crate) fn over(&self, value: f64) -> f64 {
        let above = self.at_most.map(|bound| value - bound);
        let below = self.at_least.map(|bound| bound - value);
        above.into_iter().chain(below).fold(f64::MIN, f64::max)
    }

    /// The check that it is of, as its outcomes name it.
    pub(crate) fn name(&self) -> String {
        // the one bound with no check is of the conformance cases
        self.check.clone().unwrap_or_else(|| "Conformance".into())
    }

    /// The bound as a number, for a limit line.
    pub(crate) fn bound(&self) -> f64 {
        self.at_most.or(self.at_least).unwrap_or(0.0)
    }

    pub(crate) fn too_small(&self, share: Option<f64>) -> bool {
        matches!((self.min_share, share), (Some(min), Some(share)) if share <= min)
    }

    pub(crate) fn unreferenced(&self, knob: Option<&str>) -> bool {
        knob.is_some_and(|knob| {
            self.no_reference
                .iter()
                .any(|name| name.eq_ignore_ascii_case(knob))
        })
    }

    pub(crate) fn exception(&self, module: &str, knob: Option<&str>) -> Option<&Exempt> {
        self.exempt
            .iter()
            .find(|e| e.module == module && e.knob.as_deref().is_none_or(|k| Some(k) == knob))
    }
}

/// The test, its check and the id of a measure; no check: every check of the test.
fn of_measure(measure: Measure) -> (&'static str, Test, Option<Check>) {
    let module = |id, check| (id, Test::ModuleCheck, Some(check));
    let moving = |id, check| (id, Test::KnobMovement, Some(check));
    match measure {
        Measure::Conformance => ("conformance", Test::Conformance, None),
        Measure::Clipping => module("clipping", Check::Clipping),
        Measure::Dc => module("dc", Check::Dc),
        Measure::Tail => module("tail", Check::Tail),
        Measure::Stability => module("stability", Check::Stability),
        Measure::Stereo => module("stereo", Check::Stereo),
        Measure::Correlation => module("correlation", Check::Correlation),
        Measure::Dropout => moving("dropout", Check::Dropout),
        Measure::Click => moving("click", Check::Click),
        Measure::Zipper => moving("zipper", Check::Zipper),
    }
}

impl Expectation {
    fn of(expect: &Expect) -> Self {
        let (id, test, check) = of_measure(expect.check);
        Self {
            id: id.into(),
            test,
            check: check.map(|check| check.name().into()),
            level: expect.level,
            at_most: expect.at_most,
            at_least: expect.at_least,
            limit: expect.limit.clone(),
            provisional: expect.provisional,
            exempt: expect.exempt.clone(),
            min_share: expect.min_share,
            no_reference: expect.no_reference.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Expectations {
    pub(crate) expectations: Vec<Expectation>,
}

impl Expectations {
    /// The bounds of the cases of `plans`: an error when two cases state different ones for a measure.
    pub(crate) fn of_plans<'a>(
        plans: impl IntoIterator<Item = &'a TestPlan>,
    ) -> Result<Self, String> {
        let cases = plans.into_iter().flat_map(|plan| &plan.cases);
        Self::of_bounds(cases.flat_map(|case| match case {
            Case::Check { expect } => expect.as_slice(),
            Case::Move(case) => &case.expect,
            Case::Play(_) => &[],
        }))
    }

    /// One bound for each measure of `bounds`.
    pub(crate) fn of_bounds<'a>(
        bounds: impl IntoIterator<Item = &'a Expect>,
    ) -> Result<Self, String> {
        let mut held: Vec<&Expect> = Vec::new();
        for next in bounds {
            match held.iter().find(|e| e.check == next.check) {
                None => held.push(next),
                Some(&first) if first == next => {}
                Some(first) => {
                    return Err(format!(
                        "Two bounds for {}: {} and {}.",
                        of_measure(next.check).0,
                        first.limit,
                        next.limit
                    ));
                }
            }
        }
        Ok(Self {
            expectations: held.into_iter().map(Expectation::of).collect(),
        })
    }

    pub(crate) fn of(&self, measurement: &Measurement) -> Option<&Expectation> {
        self.expectations.iter().find(|e| {
            e.test == measurement.test
                && e.check
                    .as_deref()
                    .is_none_or(|check| check == measurement.check)
        })
    }

    pub(crate) fn provisional(&self, level: Level) -> bool {
        self.expectations
            .iter()
            .any(|e| e.level == level && e.provisional)
    }
}
