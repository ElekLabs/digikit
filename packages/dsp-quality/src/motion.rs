//! The knob motion baseline: every declared knob of a module is moved while it sounds, and the faults the movement leaves in the
//! output are measured (`crate::measure`). It reports numbers and sets no limit.

mod captured;
mod course;
mod panel;
mod path;
mod recording;
mod row;
mod run;
mod wire;

pub(crate) use captured::{Captured, Noise, excluded, worst};
pub(crate) use course::Course;
#[cfg(test)]
pub(crate) use recording::Recording;
pub use path::ParameterPath;
pub(crate) use row::Row;
pub(crate) use run::{Plan, Take, run, take};

use crate::plan::{Case, MoveCase, TestPlan};

#[cfg(test)]
pub(crate) mod tests;

/// What a recorder needs to move a knob as the rig does, as JSON: the number of 32-sample blocks of the course, the encoder events
/// of a turning hand and the value to send over MIDI in each millisecond.
pub fn recording_course(plans: &[TestPlan]) -> Result<serde_json::Value, String> {
    let course = Course::of(&stock_case(plans)?.course)?;
    Ok(serde_json::json!({
        "blocks": course.blocks(),
        "turns": panel::turns(&course),
        "midi": wire::values(&course),
    }))
}

/// The movement of the plan of a stock knob (`suite::stock`).
pub(crate) fn stock_case(plans: &[TestPlan]) -> Result<&MoveCase, String> {
    plans
        .iter()
        .flat_map(|plan| &plan.cases)
        .find_map(|case| match case {
            Case::Move(case) => Some(case),
            _ => None,
        })
        .ok_or_else(|| "The test plan moves no knob.".into())
}
