use std::{f64::consts::TAU, fs, path::PathBuf};

use super::{super::course::Course, Captured};
use crate::{audio::wav, measure::BLOCK};

/// A capture of a sine in a fresh folder, with `change` applied to the moving take.
fn capture(name: &str, positions: usize, change: impl Fn(usize, f32) -> f32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dk-captured-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let samples = Course::continuous(true).blocks() * BLOCK;
    let sine = |n: usize| (0.25 * (TAU * 375.0 * n as f64 / 48_000.0).sin()) as f32;
    let stereo = |f: &dyn Fn(usize) -> f32| -> Vec<f32> {
        (0..samples).flat_map(|n| [f(n), f(n)]).collect()
    };
    fs::write(dir.join("still.wav"), wav(&stereo(&sine), 2)).unwrap();
    fs::write(
        dir.join("moving.wav"),
        wav(&stereo(&|n| change(n, sine(n))), 2),
    )
    .unwrap();
    let manifest = serde_json::json!({
        "device": "dt2 1.17", "knob": "level", "how": "midi", "stimulus": "sine", "pitch": false, "struck": false,
        "wav": "moving.wav", "still": "still.wav", "positions": vec![0.0; positions], "triggers": [0],
    });
    let path = dir.join("manifest.json");
    fs::write(&path, manifest.to_string()).unwrap();
    path
}

#[test]
fn a_step_in_the_sweep_of_a_capture_is_a_click_there_only() {
    let course = Course::continuous(true);
    let sweep = course.motions[0].1.clone();
    let at = sweep.start + 24_000;
    let path = capture("step", 0, |n, v| if n >= at { v * 1.5 } else { v });
    let captured = Captured::read(&path).unwrap();
    let click = |motion: &str| {
        let row = captured.rows.iter().find(|r| r.motion == motion).unwrap();
        row.faults.unwrap().click
    };
    assert!(click("slow sweep").added());
    assert!(!click("fast wiggle").added());
    assert!(
        (captured.signal_dbfs - -15.0).abs() < 4.0,
        "{}",
        captured.signal_dbfs
    );
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn positions_of_another_length_than_the_course_are_refused() {
    let path = capture("short", 3, |_, v| v);
    let error = Captured::read(&path).map(|_| ()).unwrap_err();
    assert!(error.contains("3 positions"), "{error}");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}
