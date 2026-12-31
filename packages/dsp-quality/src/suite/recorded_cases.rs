//! The cases of test plans, judged on recorded plays instead of the rig. This needs no SHARC core.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::module_cases::ModuleCases;
use crate::{
    QualityModule,
    plan::{Case, TestPlan},
    play::Recorded,
    result::{Status, TestResult},
};

/// Judge every play of the plans by its recording under `captures`. A case with no recording is listed as not run.
pub fn judge_cases(
    root: &Path,
    captures: &Path,
    plans: &[TestPlan],
) -> Result<ModuleCases, String> {
    let mut recordings: Vec<(Recorded, PathBuf)> = Vec::new();
    let entries = fs::read_dir(captures).map_err(|e| format!("{}: {e}", captures.display()))?;
    for entry in entries {
        let dir = entry
            .map_err(|e| format!("{}: {e}", captures.display()))?
            .path();
        if dir.join("capture.json").is_file()
            && let Some(recording) = Recorded::read(&dir)?
        {
            recordings.push((recording, dir));
        }
    }
    if recordings.is_empty() {
        return Err(format!("no recorded play under {}", captures.display()));
    }
    let mut results = Vec::new();
    let mut used = 0;
    for plan in plans.iter().filter(|plan| !plan.baseline) {
        let module = QualityModule::find(root, &plan.module)?
            .ok_or_else(|| format!("{} is not a module that the rig knows.", plan.module))?;
        let tables = module.dir().join("tests/dsp");
        for case in &plan.cases {
            let Case::Play(case) = case else { continue };
            let found = recordings.iter().find(|(r, _)| {
                r.module == plan.module && r.device == plan.device && r.case == case.name
            });
            let (status, notes) = match found {
                _ if case.not_run.is_some() => {
                    (Status::NotRun, case.not_run.iter().cloned().collect())
                }
                None => (Status::NotRun, vec!["No recording.".to_owned()]),
                Some((recording, dir)) => {
                    used += 1;
                    let judged = recording.judge(dir, case, &tables)?;
                    let status = if !judged.failures.is_empty() {
                        Status::Fail
                    } else if judged.passed == 0 {
                        Status::NotRun
                    } else {
                        Status::Pass
                    };
                    let mut notes = judged.failures;
                    if !judged.unjudged.is_empty() {
                        notes.push(format!(
                            "A recording does not show: {}.",
                            judged.unjudged.join(", ")
                        ));
                    }
                    (status, notes)
                }
            };
            results.push((
                plan.module.clone(),
                TestResult {
                    test: plan.name.clone(),
                    name: case.name.clone(),
                    device: plan.device.clone(),
                    status,
                    notes,
                    needs_baseline: false,
                },
            ));
        }
    }
    if used != recordings.len() {
        return Err(format!(
            "{} recordings name no case of the plans.",
            recordings.len() - used
        ));
    }
    Ok(ModuleCases::of(results))
}
