//! Checks of a module that move no knob: level, clipping, DC, tail, idle noise, stability, stereo, distortion and, for a machine,
//! retrigger and voice stealing. They report readings and set no limit.

mod distortion;
mod idle;
mod level;
mod reading;
mod retrigger;
mod stability;
mod stereo;
mod tail;

use crate::{
    parallel::in_order,
    subject::{Kind, Subject},
};

pub(crate) use reading::{Check, Reading};

/// What the checks cover.
pub(crate) struct Plan<'a> {
    pub(crate) module: &'a str,
    pub(crate) device: &'a str,
    pub(crate) quick: bool,
    pub(crate) threads: usize,
}

/// The settings every check is run at: the declared defaults, and every knob at its maximum.
fn settings(subject: &dyn Subject) -> [(&'static str, Vec<f64>); 2] {
    [
        ("defaults", Vec::new()),
        (
            "all knobs max",
            subject.knobs().iter().map(|k| k.hi).collect(),
        ),
    ]
}

type Run = fn(&dyn Subject, &Plan) -> Result<Vec<Reading>, String>;

pub(crate) fn check(subject: &dyn Subject, plan: &Plan) -> Result<Vec<Reading>, String> {
    let mut checks: Vec<Run> = vec![
        level::check,
        tail::check,
        idle::check,
        stability::check,
        stereo::check,
        distortion::check,
    ];
    if subject.kind() == Kind::Machine {
        checks.push(retrigger::check);
    }
    let found = in_order(plan.threads, &checks, |check| check(subject, plan))?;
    Ok(found.into_iter().flatten().collect())
}
