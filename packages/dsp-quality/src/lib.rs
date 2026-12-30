//! Offline module checks and listening comparisons for Workbench and its CLI.

pub(crate) mod audio;
mod baseline;
mod cases;
mod context;
mod control;
mod fingerprint;
mod format;
mod fx;
mod health;
mod jobs;
mod listening;
mod machine;
mod measure;
mod motion;
mod output;
mod parallel;
mod placement;
mod plan;
mod preview;
mod progress;
mod py_random;
mod report;
mod result;
mod rule;
mod source;
mod spectrum;
mod subject;
mod suite;
mod takes;

pub use control::{CANCELLED, Control, RunProgress};
pub use jobs::Jobs;
pub use measure::{
    Difference, FLOOR_DB, Fault, MotionFaults, Moving, db, difference, motion_faults, peak,
    residual, rms, without,
};
pub use motion::{ParameterPath, recording_course};
pub use plan::{PLAN_SCHEMA, TestPlan, read_plans};
pub use preview::render_configured_ab;
pub use progress::{CasePlan, Progress, ProgressSink, Stage};
pub use report::{Attachments, Format, QualityRun, run_checks, write_report};
pub use result::{Look, Report, ReportSet, emit, read_set, text};
pub use source::QualityModule;
pub use suite::{
    BaselineOptions, Declaration, ModuleCases, declare, report_page, run_baseline, run_cases,
    source_digest, stock, write_baseline, write_captured,
};
pub use takes::{CheckResult, TAKE_RATE, Take, check_takes};
