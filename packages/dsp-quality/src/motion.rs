//! The knob motion baseline: every declared knob of a module is moved while it sounds, and the faults the movement leaves in the
//! output are measured (`crate::measure`). It reports numbers and sets no limit.

mod captured;
mod course;
mod order;
mod panel;
mod path;
mod recording;
mod row;
mod run;
mod wire;

pub(crate) use captured::{Captured, Noise, excluded, worst};
pub(crate) use course::{Course, Motion};
pub(crate) use order::{examples, grouped};
pub use path::ParameterPath;
pub(crate) use row::{Row, Verdict};
pub(crate) use run::{Plan, Take, run, take};

#[cfg(test)]
mod tests;

/// What a recorder needs to move a knob as the rig does, as JSON: the number of 32-sample blocks of the course, the encoder events
/// of a turning hand and the value to send over MIDI in each millisecond.
pub fn recording_course() -> serde_json::Value {
    let course = Course::continuous(true);
    serde_json::json!({
        "blocks": course.blocks(),
        "turns": panel::turns(&course),
        "midi": wire::values(&course),
    })
}
