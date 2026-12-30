//! The cases of a module's own test files. Each passes, fails or is not judged by itself, and nothing of it changes a
//! level. They run once, on the first device of the run.

use std::slice;

use crate::{
    control::Control,
    motion::{self, ParameterPath},
    plan::{Case, MoveCase, PlayCase, TestPlan},
    result::{Expectations, Measurement, Status, TestResult, of_row},
    subject::Subject,
};

#[cfg(test)]
mod tests;

/// The device that the tests of a module run on.
pub(super) struct OwnCases<'a> {
    pub(super) module: &'a str,
    pub(super) device: &'a str,
    /// The module on the rig of the device; why there is none, when it does not run there.
    pub(super) subject: Result<&'a dyn Subject, &'a str>,
    /// What the baseline measured on this device: a `check` of a test judges these values.
    pub(super) measured: &'a [Measurement],
    /// Plays a case with fixed values and returns the failed checks; an error when it cannot run.
    pub(super) play: &'a dyn Fn(&PlayCase) -> Result<Vec<String>, String>,
    pub(super) path: ParameterPath,
    pub(super) threads: usize,
    pub(super) control: &'a Control,
}

impl OwnCases<'_> {
    /// The result of each case of the plans of `plans` that are for the device and not the baseline.
    pub(super) fn run<'a>(
        &self,
        plans: impl Iterator<Item = &'a TestPlan>,
    ) -> Result<Vec<TestResult>, String> {
        let mine = plans.filter(|plan| plan.device == self.device && !plan.baseline);
        let mut results = Vec::new();
        for (plan, case) in mine.flat_map(|plan| plan.cases.iter().map(move |case| (plan, case))) {
            self.control.check()?;
            let (name, found) = match case {
                Case::Check { expect } => (
                    "check".to_owned(),
                    Expectations::of_bounds(expect)
                        .map(|bounds| self.judged(self.measured, &bounds)),
                ),
                Case::Move(case) => (format!("move {}", case.parameter), self.moved(case)),
                Case::Play(case) if case.not_run.is_some() => (
                    case.name.clone(),
                    Ok((
                        Status::NotRun,
                        case.not_run.iter().cloned().collect::<Vec<_>>(),
                    )),
                ),
                Case::Play(case) => {
                    let found = (self.play)(case).map(|failures| {
                        let failed = !failures.is_empty();
                        let status = if failed { Status::Fail } else { Status::Pass };
                        (status, failures)
                    });
                    (case.name.clone(), found)
                }
            };
            // what could not run was not judged
            let (status, notes) =
                found.unwrap_or_else(|why| (Status::NotJudged, vec![why.to_string()]));
            results.push(TestResult {
                test: plan.name.clone(),
                name,
                device: self.device.into(),
                status,
                notes,
                needs_baseline: matches!(case, Case::Check { .. }),
            });
        }
        Ok(results)
    }

    fn judged(&self, measurements: &[Measurement], bounds: &Expectations) -> (Status, Vec<String>) {
        match self.subject {
            Ok(subject) => TestResult::bounded(
                self.module,
                measurements,
                bounds,
                Some(subject.kind().described()),
            ),
            Err(why) => (Status::NotJudged, vec![why.into()]),
        }
    }

    fn moved(&self, case: &MoveCase) -> Result<(Status, Vec<String>), String> {
        let subject = self.subject?;
        let mut case = case.clone();
        // a file writes the values of the knobs, the rig takes their words
        for (value, knob) in case.values.iter_mut().zip(subject.knobs()) {
            *value *= knob.unit;
        }
        let rows = motion::run(
            subject,
            &motion::Plan {
                module: self.module,
                device: self.device,
                path: self.path,
                moves: slice::from_ref(&case),
                threads: self.threads,
                control: self.control,
            },
        )?;
        let measurements: Vec<Measurement> = rows.iter().flat_map(of_row).collect();
        let bounds = Expectations::of_bounds(&case.expect)?;
        Ok(self.judged(&measurements, &bounds))
    }
}
