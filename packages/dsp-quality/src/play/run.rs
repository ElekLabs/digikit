//! One play case on a module: play it, and check what every case checks and what this one expects.

use std::path::Path;

use serde_json::Value;

use super::{
    Trace,
    check::{Check, Heard, on_channels},
    effect,
    machine::Machine,
};
use crate::{
    QualityModule,
    machine::{placement::MachineBuild, spec::MachineSpec},
    placement::FxBuild,
    plan::PlayCase,
    source::core,
};

/// The second fill of a new voice.
const FILL_SEED: u32 = 0x5eed_1234;

pub(crate) struct Outcome {
    /// The checks that failed.
    pub(crate) failures: Vec<String>,
    /// The samples that the case's pin is of, when it has one.
    pub(crate) pinned: Option<Vec<f32>>,
}

/// An error when the case did not run.
pub(crate) fn run(
    module: &QualityModule,
    device: &str,
    case: &PlayCase,
) -> Result<Outcome, String> {
    // the files that a test file names are beside it
    let dir = module.dir().join("tests/dsp");
    let (trace, checks) = if module.is_machine() {
        machine(module, device, case, &dir)?
    } else {
        let built = FxBuild::load(module.root(), device, &module.sources(device)?)?;
        let checks = case
            .checks
            .iter()
            .flat_map(|check| on_channels(check, true))
            .collect();
        (
            effect::render(case, &dir, &built, core(device)?, module)?,
            checks,
        )
    };
    judge(module.id(), device, &case.name, &trace, &dir, checks)
}

/// A machine plays twice: what comes out must not depend on what was in the memory before.
fn machine(
    module: &QualityModule,
    device: &str,
    case: &PlayCase,
    dir: &Path,
) -> Result<(Trace, Vec<Value>), String> {
    let spec = MachineSpec::load(module.root(), module.dir(), module.id(), device)?
        .ok_or_else(|| format!("{} has no render entry for {device}.", module.id()))?;
    let built = MachineBuild::load(module.root(), &spec)?;
    let machine = Machine {
        core: core(device)?,
        spec: &spec,
        built: &built,
    };
    let right = spec.layout.channels() == 2
        && case
            .checks
            .iter()
            .any(|check| matches!(check["channel"].as_str(), Some("right" | "both")));
    let mut trace = machine.render(case, dir, right, None)?;
    let again = machine.render(case, dir, right, Some(FILL_SEED))?;
    let differs = trace
        .output
        .iter()
        .zip(&again.output)
        .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits));
    if let Some(block) = differs {
        trace.implicit_failure.get_or_insert_with(|| {
            format!("block {block}: the output depends on what was in memory before the note")
        });
    }
    let checks = case
        .checks
        .iter()
        .flat_map(|check| on_channels(check, right))
        .collect();
    Ok((trace, checks))
}

fn judge(
    module: &str,
    device: &str,
    name: &str,
    trace: &Trace,
    dir: &Path,
    checks: Vec<Value>,
) -> Result<Outcome, String> {
    if trace.output.is_empty() {
        return Err("The rig returned no blocks.".into());
    }
    let heard = Heard {
        case: name,
        module,
        device,
        trace,
        dir,
    };
    let mut failures: Vec<String> = trace.implicit_failure.iter().cloned().collect();
    let mut pinned = None;
    for expected in checks {
        let check: Check =
            serde_json::from_value(expected.clone()).map_err(|err| err.to_string())?;
        if let Some(samples) = check.pinned(trace) {
            pinned = Some(samples);
        }
        let result = check.evaluate(&heard, expected);
        if result["ok"] == false {
            failures.push(
                format!("{}: {}", result["kind"], result["message"]).replace('"', ""),
            );
        }
    }
    Ok(Outcome { failures, pinned })
}
