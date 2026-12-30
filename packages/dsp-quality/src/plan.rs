//! A test plan (`dk.dsp-plan/1`): what a test file of `packages/dsp-test` asks of one module on one device, as plain data.
//! `packages/dsp-test/src/plan.ts` has the same shape; the fixture `tests/fixtures/dsp-plan/all.plan.json` holds the two together.

mod case;
mod check;
mod input;
mod segment;
mod sound;
mod step;

#[cfg(test)]
mod tests;

pub(crate) use case::{Case, MoveCase, PlayCase};
pub(crate) use check::{Expect, Measure};
pub(crate) use input::Input;
pub(crate) use segment::Segment;
pub(crate) use sound::Sound;
pub(crate) use step::Step;

use serde::{Deserialize, Serialize};

/// The schema a plan must name.
pub const PLAN_SCHEMA: &str = "dk.dsp-plan/1";

/// The cases of one test for one module on one device.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestPlan {
    pub(crate) schema: String,
    pub(crate) name: String,
    pub(crate) module: String,
    pub(crate) device: String,
    pub(crate) quick: bool,
    /// The plan of the baseline: it alone gives the levels. Another test passes or fails by itself.
    pub(crate) baseline: bool,
    pub(crate) cases: Vec<Case>,
}

/// The plans of a run as a test file's planner writes them; refused when one is of another schema.
pub fn read_plans(text: &[u8]) -> Result<Vec<TestPlan>, String> {
    let plans: Vec<TestPlan> =
        serde_json::from_slice(text).map_err(|e| format!("No test plan: {e}"))?;
    match plans.iter().find(|plan| plan.schema != PLAN_SCHEMA) {
        Some(plan) => Err(format!(
            "No test plan: the schema is {}, not {PLAN_SCHEMA}.",
            plan.schema
        )),
        None => Ok(plans),
    }
}
