//! The cases of the modules' own test files, run without the baseline, on every device of each module.

#[cfg(test)]
mod tests;

use std::{cell::RefCell, path::Path, path::PathBuf};

use super::{declare, find, own_cases::OwnCases};
use crate::{
    control::Control,
    motion::ParameterPath,
    plan::TestPlan,
    play,
    result::{Status, TestResult},
    subject,
};

/// What a run of module tests found.
pub struct ModuleCases {
    results: Vec<(String, TestResult)>,
    pins: Vec<Pinned>,
}

/// What a case with a pin put out, for the command that writes pins.
pub struct Pinned {
    /// The file of the pin.
    pub pin: PathBuf,
    /// Left channel at 48 kHz.
    pub samples: Vec<f32>,
}

impl ModuleCases {
    /// Results with no pins.
    pub(super) fn of(results: Vec<(String, TestResult)>) -> Self {
        Self {
            results,
            pins: Vec::new(),
        }
    }

    pub fn pins(&self) -> &[Pinned] {
        &self.pins
    }

    /// One line for each case and device, and the notes of a case below it.
    pub fn lines(&self) -> Vec<String> {
        self.results
            .iter()
            .map(|(module, result)| {
                let verdict = match result.status {
                    Status::Pass => "PASS",
                    Status::Fail => "FAIL",
                    Status::NotRun => "Not run",
                    _ => "Not judged",
                };
                let mut line = format!(
                    "{verdict} {module} {} {}: {}",
                    result.device, result.test, result.name
                );
                for note in &result.notes {
                    line.push_str("\n  ");
                    line.push_str(note);
                }
                line
            })
            .collect()
    }

    /// No case failed, and none that can be judged without the baseline was left unjudged.
    pub fn passed(&self) -> bool {
        self.results.iter().all(|(_, result)| match result.status {
            Status::Pass | Status::NotRun => true,
            Status::Fail => false,
            _ => result.needs_baseline,
        })
    }
}

/// Run the plans of `plans` over `ids`. An error when a module has no case of its own: a run of nothing passes nothing.
pub fn run_cases(
    root: &Path,
    ids: &[String],
    plans: &[TestPlan],
    threads: usize,
    control: &Control,
) -> Result<ModuleCases, String> {
    let mut results = Vec::new();
    let pins = RefCell::new(Vec::new());
    for module in find::modules(root, ids)? {
        let id = module.id();
        let before = results.len();
        for device in declare::devices(&module, false) {
            let subject = subject::load(&module, device);
            let why = subject.as_ref().err().cloned();
            let had = results.len();
            let cases = OwnCases {
                module: id,
                device,
                subject: subject.as_ref().map(AsRef::as_ref).map_err(String::as_str),
                measured: &[],
                play: &|case| {
                    let outcome = play::run(&module, device, case)?;
                    if let Some(samples) = outcome.pinned {
                        let dir = module.dir().join("tests/dsp");
                        pins.borrow_mut().push(Pinned {
                            pin: crate::fingerprint::pin_file(&dir, id, device, &case.name),
                            samples,
                        });
                    }
                    Ok(outcome.judged.result())
                },
                path: ParameterPath::Device,
                threads,
                control,
            }
            .run(plans.iter().filter(|plan| plan.module == id))?;
            results.extend(cases.into_iter().map(|case| (id.to_owned(), case)));
            // a module that did not load got no plan of its own tests
            if let Some(why) = why
                && results.len() == had
            {
                return Err(format!("{id} on {device}: {why}"));
            }
        }
        if results.len() == before {
            return Err(format!("{id} has no test case of its own."));
        }
    }
    Ok(ModuleCases {
        results,
        pins: pins.into_inner(),
    })
}
