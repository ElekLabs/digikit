//! The plays of a module's own test files, run and checked as the rig's cases are (`crate::cases`). Like those, they run once,
//! on the first device of the run.

use std::path::Path;

use serde_json::{Value, json};

use crate::{
    QualityModule,
    cases::Cases,
    placement::FxBuild,
    plan::{Case, PlayCase, Sound, TestPlan},
    progress::Observer,
    result::TestResult,
    source::core,
};

/// The case as a rig case file states it.
fn declaration(case: &PlayCase) -> Result<Value, String> {
    let input = match case.play {
        Sound::Sine { hz, dbfs, amp } => {
            let amp = amp.or_else(|| dbfs.map(|db| 10f64.powf(db / 20.0)));
            json!({"kind": "sine", "freq": hz, "amp": amp})
        }
        _ => return Err("A play with fixed values takes a sine.".into()),
    };
    let blocks = (case.seconds * 1500.0).round() as u64;
    Ok(json!({
        "name": case.name,
        "input": input,
        "step": [{"blocks": blocks, "params_f32": case.values}],
        "check": case.checks,
    }))
}

fn run_case(module: &QualityModule, device: &str, case: &PlayCase) -> Result<Vec<String>, String> {
    if module.is_machine() {
        return Err("Tests of a machine's own are not run yet.".into());
    }
    let built = FxBuild::load(module.root(), device, &module.sources(device)?)?;
    let file = toml::Value::try_from(json!({"case": [declaration(case)?]}))
        .and_then(|value| toml::to_string(&value))
        .map_err(|e| e.to_string())?;
    let results = Cases::parse(&file)?.run(
        "test plan",
        Path::new(""),
        &built,
        core(device)?,
        module,
        &mut Observer::new(None),
    );
    let failures = results.iter().flat_map(|result| {
        let checks = result["checks"].as_array().into_iter().flatten();
        let failed = checks
            .filter(|check| check["ok"] == false)
            .map(|check| format!("{}: {}", check["kind"], check["message"]).replace('"', ""));
        let stopped = result["status"]
            .as_str()
            .filter(|&status| status != "pass" && status != "fail")
            .map(|_| result["message"].as_str().unwrap_or("not run").to_owned());
        failed.chain(stopped)
    });
    Ok(failures.collect())
}

/// The plays of `plans` for `device`.
pub(super) fn run<'a>(
    module: &QualityModule,
    device: &str,
    plans: impl Iterator<Item = &'a TestPlan>,
) -> Vec<TestResult> {
    plans
        .filter(|plan| plan.device == device)
        .flat_map(|plan| plan.cases.iter().map(move |case| (plan, case)))
        .filter_map(|(plan, case)| match case {
            Case::Play(case) => Some((plan, case)),
            _ => None,
        })
        .map(|(plan, case)| {
            let failures = run_case(module, device, case).unwrap_or_else(|error| vec![error]);
            TestResult {
                test: plan.name.clone(),
                name: case.name.clone(),
                device: device.into(),
                passed: failures.is_empty(),
                failures,
            }
        })
        .collect()
}
