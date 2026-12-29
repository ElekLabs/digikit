//! The report of captures (`crate::motion::Captured`): the numbers of every row, which are the reference that may be stored, and for
//! each capture a section with picture and sound of its roughest motion, which holds the captured sound and stays local.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::example;
use crate::{
    motion::{Captured, Noise, Row, excluded, worst},
    output::publish,
};

const METHOD: &str = "A knob of a stock sound is moved on the course of the module baseline (rest, slow sweep 2 s, jump down, jump up, rest at \
middle, wiggle 8 Hz) on the emulator with the SHARC DSP; the master output is captured. Click, zipper and dip are those of \
dsp-quality's measures, in dB against the loudest resting signal (signal_dbfs). how: knob = encoder events, midi = control changes.";

/// The manifests under `dir`: `*/capture.json`, in name order.
fn manifests(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| Some(entry.ok()?.path().join("capture.json")))
        .filter(|path| path.is_file())
        .collect();
    out.sort();
    if out.is_empty() {
        return Err(format!("no capture under {}", dir.display()));
    }
    Ok(out)
}

fn rounded(db: f64) -> f64 {
    (db * 10.0).round() / 10.0
}

fn numbers(captured: &Captured, row: &Row) -> Value {
    let capture = &captured.capture;
    let (click_blind, zipper_blind) = row.blind();
    let adds_sound = capture.adds_sound.as_deref();
    let fault =
        |moving: f64, rest: f64| json!({"moving_db": rounded(moving), "rest_db": rounded(rest)});
    json!({
        "device": capture.device,
        "knob": capture.knob,
        "how": capture.how,
        "motion": row.motion,
        "pitch": capture.pitch,
        "struck": capture.struck,
        // null: no value read back, the rests are placed by the course
        "reached": captured.reached.map(|(lo, hi)| [rounded(lo), rounded(hi)]),
        "signal_dbfs": rounded(captured.signal_dbfs),
        // the share of the movement on a sounding note; the rest is left out
        "heard": (captured.heard[row.kind as usize].1 * 100.0).round() / 100.0,
        "unjudged": row.unjudged(),
        "click_blind": click_blind,
        "zipper_blind": zipper_blind,
        "click": row.faults.map(|f| fault(f.click.moving_db, f.click.rest_db)),
        "zipper": row.faults.map(|f| fault(f.zipper.moving_db, f.zipper.rest_db)),
        "dip_db": row.faults.and_then(|f| f.dip_db).map(rounded),
        "excluded": {
            "click": excluded(row, adds_sound, Noise::Click),
            "zipper": excluded(row, adds_sound, Noise::Zipper),
        },
    })
}

/// The worst row that counts towards a limit, for each noise.
fn worst_of(all: &[Captured]) -> Value {
    let rows: Vec<(&Captured, &Row)> = all
        .iter()
        .flat_map(|c| c.rows.iter().map(move |row| (c, row)))
        .collect();
    let of = |noise| {
        let listed = rows
            .iter()
            .map(|&(c, row)| (row, c.capture.adds_sound.as_deref()));
        worst(listed, noise).map(|(index, db)| {
            let (captured, row) = rows[index];
            json!({
                "db": rounded(db),
                "device": captured.capture.device,
                "knob": captured.capture.knob,
                "how": captured.capture.how,
                "motion": row.motion,
            })
        })
    };
    json!({"click": of(Noise::Click), "zipper": of(Noise::Zipper)})
}

/// Judge every capture under `dir` and write `reference.json` and `sections/` into `out`.
pub fn write_captured(dir: &Path, out: &Path) -> Result<PathBuf, String> {
    let sections = out.join("sections");
    for folder in [out.join("wav"), sections.clone()] {
        fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let write = |path: &Path, bytes: &[u8]| {
        publish(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut all = Vec::new();
    for manifest in manifests(dir)? {
        let captured = Captured::read(&manifest)?;
        let roughest = captured
            .rows
            .iter()
            .filter(|row| row.faults.is_some())
            .max_by(|a, b| a.severity().total_cmp(&b.severity()));
        if let Some(row) = roughest {
            let section = example::knob(out, 0, row, &captured.capture.how, &captured.take)?;
            let name = manifest
                .parent()
                .and_then(Path::file_name)
                .unwrap_or_default();
            write(
                &sections.join(name).with_extension("html"),
                section.as_bytes(),
            )?;
        }
        all.push(captured);
    }
    let rows: Vec<Value> = all
        .iter()
        .flat_map(|c| c.rows.iter().map(move |row| numbers(c, row)))
        .collect();
    let data = json!({
        "method": METHOD,
        "repeat": "docs/INSTRUMENTATION.md, \"Stock reference for knob movements\"",
        "limit_rule": "worst: the highest click or zipper level that a movement adds (6 dB over rest) among the rows with no entry in excluded",
        "worst": worst_of(&all),
        "rows": rows,
    });
    let data = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    let path = out.join("reference.json");
    write(&path, &data)?;
    Ok(path)
}
