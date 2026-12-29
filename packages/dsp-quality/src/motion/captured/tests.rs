use std::{f64::consts::TAU, fs, path::PathBuf};

use super::{super::course::Course, Captured};
use crate::{audio::wav, measure::BLOCK};

/// A capture of a sine in a fresh folder, with `change` applied to the moving take.
fn capture(name: &str, positions: &[f64], change: impl Fn(usize, f32) -> f32) -> PathBuf {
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
        "wav": "moving.wav", "still": "still.wav", "positions": positions, "triggers": [0],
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
    let path = capture("step", &[], |n, v| if n >= at { v * 1.5 } else { v });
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
    let path = capture("short", &[0.0; 3], |_, v| v);
    let error = Captured::read(&path).map(|_| ()).unwrap_err();
    assert!(error.contains("3 positions"), "{error}");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

/// The positions of a knob that was read back over its whole course.
fn read_back() -> Vec<f64> {
    Course::continuous(true).positions
}

fn refusals(path: &std::path::Path) -> Vec<Option<&'static str>> {
    let captured = Captured::read(path).unwrap();
    captured.rows.iter().map(|r| r.unjudged()).collect()
}

fn remove(path: &std::path::Path) {
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_knob_that_was_not_read_and_changed_nothing_is_not_judged() {
    let unread = capture("unread", &[], |_, v| v);
    let stuck = capture("stuck", &vec![0.0; read_back().len()], |_, v| v);
    for path in [unread, stuck] {
        assert_eq!(refusals(&path), vec![Some("knob not proved to move"); 3]);
        remove(&path);
    }
}

#[test]
fn a_clear_change_of_the_sound_proves_a_knob_that_cannot_be_read() {
    let path = capture("heard", &[], |n, v| if n > 100_000 { v * 0.5 } else { v });
    assert_eq!(refusals(&path), vec![None; 3]);
    remove(&path);
}

#[test]
fn a_held_note_that_ends_proves_nothing() {
    let path = capture(
        "ended",
        &read_back(),
        |n, v| if n > 60_000 { 0.0 } else { v },
    );
    assert_eq!(refusals(&path), vec![Some("the note ended"); 3]);
    remove(&path);
}

#[test]
fn a_recording_that_ends_early_has_no_click_at_its_end() {
    let path = capture("early", &read_back(), |_, v| v);
    let samples = read_back().len() * BLOCK - BLOCK;
    // the sine at its peak in the last recorded sample
    let short: Vec<f32> = (0..samples)
        .flat_map(|n| {
            let v = (0.25 * (TAU * 375.0 * (n + 33) as f64 / 48_000.0).sin()) as f32;
            [v, v]
        })
        .collect();
    fs::write(path.with_file_name("moving.wav"), wav(&short, 2)).unwrap();
    let captured = Captured::read(&path).unwrap();
    for row in &captured.rows {
        let click = row.faults.unwrap().click;
        assert!(click.rest_db < -60.0, "{}: {}", row.motion, click.rest_db);
    }
    remove(&path);
}
