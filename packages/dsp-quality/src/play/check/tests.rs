use std::{f64::consts::TAU, path::Path};

use serde_json::{Value, json};

use super::{Check, Heard, Trace};

/// Blocks of two channels from a function of the sample number.
fn blocks(n: usize, left: impl Fn(f64) -> f64, right: impl Fn(f64) -> f64) -> Vec<[f32; 64]> {
    (0..n)
        .map(|block| {
            std::array::from_fn(|i| {
                let t = (block * 32 + i % 32) as f64 / 48_000.0;
                (if i < 32 { left(t) } else { right(t) }) as f32
            })
        })
        .collect()
}

fn heard(trace: &Trace, spec: Value) -> (bool, Value) {
    let check: Check = serde_json::from_value(spec.clone()).unwrap();
    let heard = Heard {
        case: "",
        module: "",
        device: "",
        trace,
        dir: Path::new(""),
    };
    let result = check.evaluate(&heard, spec);
    (result["ok"] == true, result["observed"].clone())
}

fn sine(hz: f64, amp: f64) -> impl Fn(f64) -> f64 {
    move |t| amp * (TAU * hz * t).sin()
}

#[test]
fn a_tone_and_its_image_are_fitted_together() {
    // 160 blocks are about 21 cycles of the 200 Hz between them: by itself the image would read 40 dB under the tone
    let both = |t| sine(1100.0, 0.5)(t) + sine(900.0, 0.0005)(t);
    let trace = Trace {
        output: blocks(160, both, both),
        ..Trace::default()
    };
    let spec = json!({"kind": "tone-fit", "freq": 1100, "amp": 0.5, "tol": 0.001,
        "image_freq": 900, "image_db_min": 59});
    let (ok, observed) = heard(&trace, spec.clone());
    assert!(ok, "{observed}");
    assert!((observed["imageDbDown"].as_f64().unwrap() - 60.0).abs() < 0.1);
    let mut strict = spec;
    strict["image_db_min"] = json!(61);
    assert!(!heard(&trace, strict).0);
    assert!(
        !heard(
            &trace,
            json!({"kind": "tone-fit", "freq": 1100, "amp": 0.45, "tol": 0.001})
        )
        .0
    );
}

#[test]
fn a_stable_tone_keeps_its_level_and_phase() {
    let trace = Trace {
        output: blocks(200, sine(1100.0, 0.5), sine(1100.0, 0.5)),
        ..Trace::default()
    };
    let spec = |freq: f64, drift: f64| {
        json!({"kind": "tone-stable", "freq": freq, "windows": 4, "window_blocks": 40, "amp": 0.5,
            "tol": 0.01, "amp_spread": 1e-3, "phase_drift": drift})
    };
    assert!(heard(&trace, spec(1100.0, 1e-2)).0);
    assert!(!heard(&trace, spec(1100.5, 1e-4)).0);
}

#[test]
fn the_two_channels_are_the_same_or_not() {
    let spec = json!({"kind": "same-channels", "blocks": [1, 3]});
    let same = Trace {
        output: blocks(4, sine(100.0, 0.5), sine(100.0, 0.5)),
        ..Trace::default()
    };
    assert!(heard(&same, spec.clone()).0);
    let other = Trace {
        output: blocks(4, sine(100.0, 0.5), sine(100.0, 0.4)),
        ..Trace::default()
    };
    assert!(!heard(&other, spec).0);
}

#[test]
fn an_output_is_its_input_times_a_gain_within_a_part_of_the_peak() {
    let trace = Trace {
        input: blocks(2, |_| 0.5, |_| 0.5),
        output: blocks(2, |_| 0.75, |_| 0.75),
        ..Trace::default()
    };
    let gain = |gain: f64| json!({"kind": "scales-input", "channel": "both", "gain": gain});
    assert!(heard(&trace, gain(1.5)).0);
    assert!(!heard(&trace, gain(1.4)).0);
    assert!(!heard(&trace, gain(1.5 + 1e-5)).0);
}

#[test]
fn a_check_of_a_play_that_is_too_short_fails() {
    let output = blocks(4, sine(100.0, 0.5), sine(100.0, 0.5));
    let short = Trace {
        output,
        instructions: vec![10],
        ..Trace::default()
    };
    let steady = json!({"kind": "tone-stable", "freq": 100, "amp": 0.5, "tol": 1,
        "amp_spread": 1, "phase_drift": 10});
    assert!(!heard(&short, steady).0);
    let cost = json!({"kind": "instructions", "of": "steady", "max": 100});
    assert!(!heard(&short, cost).0);
}
