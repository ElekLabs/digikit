//! A play case as a rig case states it.

use serde_json::{Value, json};

use crate::plan::{Input, PlayCase, Step};

fn input(play: &Input) -> Value {
    match play {
        Input::Sine { hz, dbfs, amp } => {
            let amp = amp.or_else(|| dbfs.map(|db| 10f64.powf(db / 20.0)));
            json!({"kind": "sine", "freq": hz, "amp": amp})
        }
        Input::Recording { file } => json!({"kind": "table", "file": file}),
        Input::SquareNoise { amp } => json!({"kind": "square-noise", "amp": amp}),
        Input::Unrepeating => json!({"kind": "sin-index"}),
    }
}

fn step(step: &Step) -> Value {
    let mut declared = json!({"blocks": step.blocks, "params_f32": step.values});
    if let Some(mix) = step.mix {
        declared["mix"] = json!(mix.to_bits());
    }
    if let Some(each) = &step.each {
        declared["each_f32"] = json!([each.index, each.values]);
    }
    declared
}

/// A check with no channel holds on every channel: a tone is measured on each one by itself.
fn on_channels(check: &Value) -> Vec<Value> {
    let kind = check["kind"].as_str().unwrap_or_default();
    if !check["channel"].is_null() || matches!(kind, "instructions" | "same-channels") {
        return vec![check.clone()];
    }
    let on = |channel: &str| {
        let mut check = check.clone();
        check["channel"] = json!(channel);
        check
    };
    if kind.starts_with("tone") {
        vec![on("left"), on("right")]
    } else {
        vec![on("both")]
    }
}

pub(super) fn of(case: &PlayCase) -> Value {
    let checks: Vec<Value> = case.checks.iter().flat_map(on_channels).collect();
    let mut declared = json!({
        "name": case.name,
        "input": input(&case.play),
        "step": case.steps.iter().map(step).collect::<Vec<_>>(),
        "check": checks,
    });
    // a case that sets a mix looks at the output after it
    if case.steps.iter().any(|step| step.mix.is_some()) {
        declared["observe"] = json!("master");
        if let Some(mix) = case.steps.first().and_then(|step| step.mix) {
            declared["mix"] = json!(mix.to_bits());
        }
    }
    declared
}
