//! A play case of a test plan through a module, rendered and checked as the rig's cases are (`crate::cases`).

mod declaration;

#[cfg(test)]
mod tests;

use crate::{
    QualityModule, cases::Cases, placement::FxBuild, plan::PlayCase, progress::Observer,
    source::core,
};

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
    let results = Cases::one(&case.name, declaration::of(case)).run(
        "test plan",
        // the files that a test file names are beside it
        &module.dir().join("tests/dsp"),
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
