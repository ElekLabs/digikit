//! Execute the shared FX conformance matrix through the native master hook.

mod matrix;
mod starts;

#[cfg(test)]
mod tests;

use device_profile::Registry;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sharc_native::GenCore;

use crate::{
    QualityModule,
    fx::{FxBlock, FxRig},
    placement::FxBuild,
    progress::{CasePlan, Observer, Progress, Stage, case_id},
    py_random::PyRandom,
    rule::Finding,
    source::read,
};
use matrix::{Case, Matrix, parameter_word};

const FILE: &str = "packages/sharc-rig-kit/src/fx-baseline.toml";
const SEED: u64 = 0xd1617;
const ADAPTER_BUDGET: u64 = 900;
const MASTER_BOUND: f32 = 8.0;
const HOOK_HEALTH: &str = "hook health";
const MASTER_PEAK: &str = "master peak";
const INSTRUCTION_BUDGET: &str = "instruction budget";
const ANY_START: &str = "same from any start";

pub(crate) fn run(
    built: &FxBuild,
    core: &'static GenCore,
    module: &QualityModule,
    device: &str,
    progress: &mut Observer<'_>,
) -> Result<Value, String> {
    let contents = read(&module.root().join(FILE))?;
    let matrix: Matrix = toml::from_str(&contents).map_err(|err| format!("{FILE}: {err}"))?;
    let effect_budget = effect_budget()?;
    let knobs = module.knob_ranges()?;
    let linked = built.hash();
    let process = module.process();
    let desc = module.desc();
    let open = || FxRig::open(core, built, &process, &desc, &[], 1.0_f32.to_bits(), true);
    let rig = open()?;
    let n_params = rig.desc()[2] as usize;
    let cases = matrix
        .cases(n_params)
        .map_err(|err| format!("{FILE}: {err}"))?;
    progress.emit(|| Progress::CaseList {
        section: Stage::Baseline,
        cases: cases
            .iter()
            .enumerate()
            .map(|(index, case)| CasePlan {
                id: case_id(FILE, index),
                name: case.name.clone(),
                device: Some(device.into()),
                tap: Some("fx-master".into()),
                total_blocks: Some(case.blocks),
                check_names: [HOOK_HEALTH, MASTER_PEAK, INSTRUCTION_BUDGET]
                    .into_iter()
                    .chain(case.any_start.then_some(ANY_START))
                    .map(str::to_owned)
                    .collect(),
            })
            .collect(),
    });
    let mut first_rig = Some(rig);
    let cases: Vec<_> = cases
        .into_iter()
        .enumerate()
        .map(|(index, case)| {
            let id = case_id(FILE, index);
            progress.start_case(&id);
            let rig = first_rig.take().map_or_else(open, Ok);
            let result = case_result(
                &case,
                (rig, &open),
                &knobs,
                effect_budget,
                &linked,
                device,
                |completed| {
                    progress.blocks(&id, completed, case.blocks);
                },
            );
            progress.finish_case(&id, &result);
            result
        })
        .collect();
    let passed = cases.iter().all(|case| case["status"] == "pass");
    Ok(json!({
        "status": if passed { "pass" } else { "fail" },
        "file": FILE,
        "sha256": format!("{:x}", Sha256::digest(contents.as_bytes())),
        "linkedSha256": linked,
        "device": device,
        "nParams": n_params,
        "budget": {"effect": effect_budget, "adapter": ADAPTER_BUDGET},
        "cases": cases,
    }))
}

fn effect_budget() -> Result<u64, String> {
    let registry = Registry::embedded().map_err(|err| err.to_string())?;
    let fx_max = patchkit_firmware::devdata::all()
        .iter()
        .filter(|device| {
            device.digikit_id.is_some()
                && registry
                    .card_layout(&device.short)
                    .is_some_and(|card| card.store.is_some())
        })
        .filter_map(|device| device.limit_of("fx_slots"))
        .max()
        .filter(|&slots| slots > 0)
        .ok_or("no FX slots in the device registry")?;
    let budgets = patchkit_gen::budget_cli::budget_json(
        &[],
        Some(fx_max),
        dkprof::budget::DEFAULT_BUDGET_PCT,
    )
    .map_err(|err| err.to_string())?;
    budgets["fx_budget"]
        .as_u64()
        .ok_or_else(|| "no FX instruction budget".into())
}

fn case_result(
    case: &Case,
    // the rig of the case, and how a case with more starts opens another
    (rig, open): (Result<FxRig, String>, &dyn Fn() -> Result<FxRig, String>),
    knobs: &[[f32; 2]],
    effect_budget: u64,
    linked: &str,
    device: &str,
    blocks: impl FnMut(usize),
) -> Value {
    let budget = effect_budget + ADAPTER_BUDGET;
    let mut result = json!({
        "case": case.name,
        "group": case.group,
        "device": device,
        "tap": "fx-master",
        "status": "error",
        "settings": {
            "input": case.signal.name(),
            "blocks": case.blocks,
            "parameters": case.words.settings(),
            "toggleEvery": case.toggle,
            "seed": SEED,
        },
        "linkedSha256": linked,
        "checks": [],
    });
    let played = rig.and_then(|mut rig| {
        let mut trace = run_case(case, &mut rig, knobs, budget, blocks)?;
        let mut difference = None;
        if case.any_start && trace.passed() {
            let later = starts::play(case, &mut rig, open, knobs, budget)?;
            difference = starts::judge(&mut trace, later);
        }
        Ok((trace, difference))
    });
    let (trace, difference) = match played {
        Ok(played) => played,
        Err(message) => {
            result["message"] = json!(message);
            return result;
        }
    };
    let checks = report_checks(case, device, &trace, difference.as_deref(), effect_budget);
    result["status"] = json!(if checks.iter().all(|check| check["ok"] == true) {
        "pass"
    } else {
        "fail"
    });
    result["checks"] = json!(checks);
    result["steady"] = json!(trace.steady.unwrap_or(0));
    result["counts"] = json!({
        "blocks": trace.blocks,
        "instructionUnit": "rig-instruction",
        "instructionScope": "FX adapter call",
        "totalInstructions": trace.total,
        "firstBlockInstructions": trace.first,
        "worstBlockInstructions": trace.worst,
    });
    result
}

fn report_checks(
    case: &Case,
    device: &str,
    trace: &Trace,
    difference: Option<&str>,
    effect_budget: u64,
) -> Vec<Value> {
    let rule = |kind, failure, judged, observed, expected| {
        Finding::of_blocks(failure, judged, case.blocks)
            .entry(&case.name, device, kind, observed, expected)
    };
    let mut checks = vec![
        rule(
            HOOK_HEALTH,
            trace.hook_failure.as_deref(),
            trace.health_blocks,
            json!({"checkedBlocks": trace.health_blocks}),
            json!({"returned": true, "registersRestored": true, "guardFaults": 0, "foreignStores": 0}),
        ),
        rule(
            MASTER_PEAK,
            trace.master_failure.as_deref(),
            trace.master_blocks,
            json!({"checkedBlocks": trace.master_blocks, "peak": trace.master_peak}),
            json!({"bound": MASTER_BOUND, "finite": true}),
        ),
        rule(
            INSTRUCTION_BUDGET,
            trace.budget_failure.as_deref(),
            trace.budget_blocks,
            json!({"checkedBlocks": trace.budget_blocks, "worstInstructions": trace.steady}),
            json!({"limit": effect_budget + ADAPTER_BUDGET, "effect": effect_budget, "adapter": ADAPTER_BUDGET}),
        ),
    ];
    if case.any_start {
        // a play that broke a rule was not compared
        let finding = match difference {
            Some(why) => Finding::Broke(why),
            None if !trace.passed() => Finding::NotJudged(
                "Not judged: a rule broke on a start, so not every output was compared.".into(),
            ),
            None => Finding::Held,
        };
        checks.push(finding.entry(
            &case.name,
            device,
            ANY_START,
            json!({"checkedBlocks": trace.masters.len()}),
            json!({"outputEqual": true, "seed": starts::SEED}),
        ));
    }
    checks
}

#[derive(Default)]
struct Trace {
    blocks: usize,
    total: u64,
    first: Option<u64>,
    worst: Option<u64>,
    steady: Option<u64>,
    master_blocks: usize,
    master_peak: Option<f32>,
    budget_blocks: usize,
    /// The blocks that the hook health rule saw. Like the two counts above, the least of all starts of the case.
    health_blocks: usize,
    hook_failure: Option<String>,
    master_failure: Option<String>,
    budget_failure: Option<String>,
    masters: Vec<[f32; 64]>,
}

impl Trace {
    /// Count block `k` and hold it to the rules of a case; false when it broke one.
    fn judge(&mut self, k: usize, block: &FxBlock, budget: u64) -> bool {
        self.blocks += 1;
        self.health_blocks += 1;
        self.total += block.instructions;
        self.first.get_or_insert(block.instructions);
        self.worst = self.worst.max(Some(block.instructions));
        if let Some(why) = &block.implicit_failure {
            self.hook_failure = Some(format!("Block {k} ({why})"));
            return false;
        }
        self.master_blocks += 1;
        self.masters.push(block.master);
        for (index, &sample) in block.master.iter().enumerate() {
            if sample.is_finite() {
                let peak = self.master_peak.unwrap_or(0.0).max(sample.abs());
                self.master_peak = Some(peak);
            }
            if !sample.is_finite() || sample.abs() > MASTER_BOUND {
                self.master_failure =
                    Some(format!("Master sample {index} of block {k} is {sample}"));
                return false;
            }
        }
        self.budget_blocks += 1;
        self.steady = self.steady.max(Some(block.instructions));
        if block.instructions > budget {
            self.budget_failure = Some(format!(
                "Block {k} used {} instructions with a limit of {budget}",
                block.instructions
            ));
            return false;
        }
        true
    }

    fn passed(&self) -> bool {
        self.hook_failure.is_none()
            && self.master_failure.is_none()
            && self.budget_failure.is_none()
    }
}

fn run_case(
    case: &Case,
    rig: &mut FxRig,
    knobs: &[[f32; 2]],
    budget: u64,
    mut blocks: impl FnMut(usize),
) -> Result<Trace, String> {
    let mut signal_rng = PyRandom::new(SEED);
    let mut context_rng = PyRandom::new(SEED);
    let mut param_rng = case.words.seed().map(PyRandom::new);
    let mut trace = Trace::default();
    let mut enabled = true;
    let mut words = vec![0; rig.desc()[2] as usize];

    for k in 0..case.blocks {
        for (j, word) in words.iter_mut().enumerate() {
            let raw = case.words.raw(k, j, &mut param_rng);
            *word = parameter_word(raw, knobs.get(j));
        }
        rig.set_param_words(&words)?;
        if case
            .toggle
            .is_some_and(|interval| k != 0 && k % interval.get() as usize == 0)
        {
            enabled = !enabled;
            rig.set_enabled(enabled)?;
        }
        let input = case.signal.block(k, &mut signal_rng);
        rig.draw_hostile_context(&mut context_rng);
        let block = rig.block(&input, None, false)?;
        blocks(k + 1);
        if !trace.judge(k, &block, budget) {
            break;
        }
    }
    Ok(trace)
}
