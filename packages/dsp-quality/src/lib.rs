//! Offline module checks and listening comparisons for Workbench and its CLI.

pub(crate) mod audio;
mod baseline;
mod cases;
mod context;
mod fingerprint;
mod format;
mod fx;
mod health;
mod listening;
mod machine;
mod measure;
mod motion;
mod output;
mod parallel;
mod placement;
mod preview;
mod progress;
mod py_random;
mod report;
mod sheet;
mod source;
mod spectrum;
mod subject;
mod takes;

pub use measure::{
    Difference, FLOOR_DB, Fault, MotionFaults, Moving, db, difference, motion_faults, peak,
    residual, rms, without,
};
pub use motion::{ParameterPath, recording_course};
pub use preview::render_configured_ab;
pub use progress::{CasePlan, Progress, ProgressSink, Stage};
pub use report::{Attachments, Format, QualityRun, run_checks, write_report};
pub use sheet::{BaselineOptions, write_baseline, write_captured};
pub use source::QualityModule;
pub use takes::{CheckResult, TAKE_RATE, Take, check_takes};
