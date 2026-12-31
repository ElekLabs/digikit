//! The DSP baseline and the test cases of modules on the SHARC rig, for Workbench and `dsp-motion`.

pub(crate) mod audio;
mod baseline;
mod context;
mod control;
mod fingerprint;
mod fx;
mod health;
mod jobs;
mod machine;
mod measure;
mod motion;
mod output;
mod parallel;
mod placement;
mod plan;
mod play;
mod progress;
mod py_random;
mod result;
mod rule;
mod source;
mod spectrum;
mod subject;
mod suite;
mod takes;

pub use audio::mono_wav;
pub use control::{CANCELLED, Control, RunProgress};
pub use jobs::Jobs;
pub use measure::{
    Difference, FLOOR_DB, Fault, MotionFaults, Moving, db, difference, motion_faults, peak,
    residual, rms, without,
};
pub use motion::{ParameterPath, recording_course};
pub use plan::{PLAN_SCHEMA, TestPlan, read_plans};
pub use progress::{CasePlan, Progress, ProgressSink, Stage};
pub use result::{Format, Look, Report, ReportSet, emit, read_set, text};
pub use source::QualityModule;
pub use suite::{
    BaselineOptions, Declaration, ModuleCases, Pinned, declare, judge_cases, report_page,
    run_baseline, run_cases, source_digest, stock, write_baseline, write_captured,
};
pub use takes::{CheckResult, TAKE_RATE, Take, check_takes};
