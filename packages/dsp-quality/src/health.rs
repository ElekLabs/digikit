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
#[cfg(test)]
mod tests;

use crate::{
    control::Control,
    parallel::in_order,
    subject::{Kind, Subject},
};

pub(crate) use reading::{Check, Evidence, Reading};

/// What the checks cover.
pub(crate) struct Plan<'a> {
    pub(crate) module: &'a str,
    pub(crate) device: &'a str,
    pub(crate) quick: bool,
    pub(crate) threads: usize,
    pub(crate) control: &'a Control,
}

/// Every knob at its maximum.
fn at_max(subject: &dyn Subject) -> Vec<f64> {
    subject.knobs().iter().map(|k| k.hi).collect()
}

/// The settings a check is run at: the declared defaults, and in a full run every knob at its maximum.
fn settings(subject: &dyn Subject, plan: &Plan) -> Vec<(&'static str, Vec<f64>)> {
    let mut out = vec![("defaults", Vec::new())];
    if !plan.quick {
        out.push(("all knobs max", at_max(subject)));
    }
    out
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
    let steps = plan
        .control
        .stage(plan.module, plan.device, "Checks", checks.len());
    let found = in_order(plan.threads, &checks, |check| {
        steps.check()?;
        let readings = check(subject, plan);
        steps.finished_one();
        readings
    })?;
    Ok(found.into_iter().flatten().collect())
}
