//! The report of captures (`crate::motion::Captured`): the numbers of every row, which are the reference that may be stored, and,
//! with a report page, `captured.html` with the failures of each capture, which holds the captured sound and stays local.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::assemble;
use crate::{
    Format,
    motion::{Captured, Noise, Row, excluded, stock_case, worst},
    output::publish,
    plan::TestPlan,
    result::{Expectations, Look, ReportSet, emit, fault_plot, of_row},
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
        "unjudged": row.unjudged(),
        "click_blind": click_blind,
        "zipper_blind": zipper_blind,
        "click": row.faults.map(|f| fault(f.click.moving_db, f.click.rest_db)),
        "zipper": row.faults.map(|f| fault(f.zipper.moving_db, f.zipper.rest_db)),
        "dip_db": row.faults.and_then(|f| f.dip_db).map(rounded),
        "excluded": {
            "click": excluded(row, capture.declared(), Noise::Click),
            "zipper": excluded(row, capture.declared(), Noise::Zipper),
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
        let listed = rows.iter().map(|&(c, row)| (row, c.capture.declared()));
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

/// The report of one capture: its rows judged like those of a module.
fn report(captured: &Captured, plans: &[TestPlan]) -> Result<crate::result::Report, String> {
    let capture = &captured.capture;
    let mut rows = Vec::new();
    let mut measurements = Vec::new();
    for row in &captured.rows {
        for measurement in of_row(row) {
            measurements.push(measurement);
            rows.push(row);
        }
    }
    let header = assemble::Header {
        module: format!("stock {} {}", capture.device, capture.knob),
        name: capture.how.clone(),
        version: String::new(),
        digest: String::new(),
        quick: false,
        path: capture.how.clone(),
        devices: vec![capture.device.clone()],
        seconds: 0.0,
        not_run: Vec::new(),
        tests: Vec::new(),
        measured_on: None,
    };
    let expectations = Expectations::of_plans(plans)?;
    assemble::report(header, expectations, measurements, |index, expected| {
        Some(fault_plot(rows[index], expected, &captured.take))
    })
}

/// Judge every capture under `dir` and write `reference.json` into `out`, and with `template` also `captured.html`. `plans` are
/// those of [`crate::stock`].
pub fn write_captured(
    dir: &Path,
    out: &Path,
    plans: &[TestPlan],
    template: Option<&str>,
) -> Result<PathBuf, String> {
    let course = &stock_case(plans)?.course;
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let write = |path: &Path, bytes: &[u8]| {
        publish(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    let (mut all, mut reports) = (Vec::new(), Vec::new());
    for manifest in manifests(dir)? {
        let captured = Captured::read(&manifest, course)?;
        if template.is_some() {
            reports.push(report(&captured, plans)?);
        }
        all.push(captured);
    }
    if let Some(template) = template {
        let set = ReportSet::new(reports);
        let page = emit(&set, Format::Html, Some(template), Look::default())?;
        write(&out.join("captured.html"), page.as_bytes())?;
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
