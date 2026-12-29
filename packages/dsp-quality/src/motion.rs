//! The motion baseline: every declared knob of a module is moved while it sounds on the SHARC rig, and the faults the movement
//! leaves in the output are measured (`crate::measure`). It reports numbers and sets no limit.

mod course;
mod fx;
mod knob;
mod machine;
mod parallel;
mod picture;
mod report;
mod run;
mod stimulus;
mod subject;

pub use report::write_motion_report;
