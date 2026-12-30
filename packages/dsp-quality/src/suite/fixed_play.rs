//! One sine with fixed values through a module, checked as the rig's cases are (`crate::cases`).

use std::path::Path;

use serde_json::{Value, json};

use crate::{
    QualityModule,
    cases::Cases,
    placement::FxBuild,
    plan::{PlayCase, Sound},
    progress::Observer,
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

/// The checks of `case` that failed; an error when it did not run.
pub(super) fn run(
    module: &QualityModule,
    device: &str,
    case: &PlayCase,
) -> Result<Vec<String>, String> {
    if module.is_machine() {
        return Err("Plays with fixed values are not run on a machine yet.".into());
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
    let mut failures = Vec::new();
    for result in &results {
        let checks = result["checks"].as_array().into_iter().flatten();
        failures.extend(
            checks
                .filter(|check| check["ok"] == false)
                .map(|check| format!("{}: {}", check["kind"], check["message"]).replace('"', "")),
        );
        if let Some(status) = result["status"].as_str()
            && status != "pass"
            && status != "fail"
        {
            return Err(result["message"].as_str().unwrap_or("not run").to_owned());
        }
    }
    Ok(failures)
}
