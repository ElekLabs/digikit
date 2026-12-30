use std::{f64::consts::TAU, fs, path::PathBuf};

use super::{
    super::tests::{continuous, segments},
    Captured,
};
use crate::{audio::wav, measure::BLOCK};

/// A capture of a sine in a fresh folder, with `change` applied to the moving take.
fn capture(name: &str, positions: &[f64], change: impl Fn(usize, f32) -> f32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dk-captured-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let samples = continuous(true).blocks() * BLOCK;
    let sine = |n: usize| (0.25 * (TAU * 375.0 * n as f64 / 48_000.0).sin()) as f32;
    let stereo = |f: &dyn Fn(usize) -> f32| -> Vec<f32> {
        (0..samples).flat_map(|n| [f(n), f(n)]).collect()
    };
    fs::write(
        dir.join("moving.wav"),
        wav(&stereo(&|n| change(n, sine(n))), 2),
    )
    .unwrap();
    let manifest = serde_json::json!({
        "device": "dt2 1.17", "knob": "level", "how": "midi", "stimulus": "sine", "pitch": false, "struck": false,
        "wav": "moving.wav", "positions": positions, "triggers": [0],
    });
    let path = dir.join("manifest.json");
    fs::write(&path, manifest.to_string()).unwrap();
    path
}

#[test]
fn a_step_in_the_sweep_of_a_capture_is_a_click_there_only() {
    let course = continuous(true);
    let sweep = course.motions[0].1.clone();
    let at = sweep.start + 24_000;
    let path = capture("step", &[], |n, v| if n >= at { v * 1.5 } else { v });
    let captured = Captured::read(&path, &segments(true)).unwrap();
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
    let error = Captured::read(&path, &segments(true))
        .map(|_| ())
        .unwrap_err();
    assert!(error.contains("3 positions"), "{error}");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

/// The positions of a knob that was read back over its whole course.
fn read_back() -> Vec<f64> {
    continuous(true).positions
}

fn refusals(path: &std::path::Path) -> Vec<Option<&'static str>> {
    let captured = Captured::read(path, &segments(true)).unwrap();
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
    let captured = Captured::read(&path, &segments(true)).unwrap();
    for row in &captured.rows {
        let click = row.faults.unwrap().click;
        assert!(click.rest_db < -60.0, "{}: {}", row.motion, click.rest_db);
    }
    remove(&path);
}

/// A take whose note is struck every 250 ms.
fn struck(name: &str, change: impl Fn(usize, f32) -> f32) -> PathBuf {
    let path = capture(name, &read_back(), change);
    let blocks = continuous(true).blocks();
    let triggers: Vec<usize> = (1..blocks).step_by(375).collect();
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["struck"] = true.into();
    manifest["triggers"] = triggers.into();
    fs::write(&path, manifest.to_string()).unwrap();
    path
}

#[test]
fn a_held_note_that_ends_in_a_movement_is_neither_clean_nor_a_click() {
    let sweep = continuous(true).motions[0].1.clone();
    let at = sweep.start + 24_000;
    let path = capture("ends", &read_back(), |n, v| if n >= at { 0.0 } else { v });
    assert_eq!(refusals(&path), vec![Some("the note ended"); 3]);
    remove(&path);
}

/// The blocks in which the knob of the course is under `at`: a filter closed there silences the note.
fn closed(n: usize) -> bool {
    continuous(true).positions[n / BLOCK] < 0.2
}

#[test]
fn a_note_silenced_by_a_closed_filter_and_back_is_judged() {
    let path = struck("filter", |n, v| if closed(n) { 0.0 } else { v });
    let captured = Captured::read(&path, &segments(true)).unwrap();
    assert!(captured.rows.iter().all(|r| r.unjudged().is_none()));
    remove(&path);
}

#[test]
fn a_struck_note_whose_sample_ends_is_not_judged() {
    let sweep = continuous(true).motions[0].1.clone();
    // from early in the sweep on, each note is 20 ms long
    let blip = move |n: usize, v: f32| {
        if n >= sweep.start && (n + 12_000 - BLOCK) % 12_000 >= 960 {
            0.0
        } else {
            v
        }
    };
    let path = struck("blip", blip);
    assert_eq!(refusals(&path), vec![Some("the note ended"); 3]);
    remove(&path);
}
