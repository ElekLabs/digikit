//! The layout and the text of the page.

use std::fmt::Write;

use super::{BaselineOptions, module_run::ModuleRun, overview::overview, tables};
use crate::motion::ParameterPath;

const STYLE: &str = "body{font:14px/1.45 sans-serif;margin:24px auto;padding:0 16px;color:#222;background:#fff;max-width:1120px}\
table{border-collapse:collapse;font-size:12px}td,th{border:1px solid #ccc;padding:2px 6px;text-align:left}\
.wide{overflow-x:auto}td.f,tr.f{background:#fbe0da}td.n{color:#999}.players{display:flex;gap:16px;flex-wrap:wrap}\
figure{margin:4px 0}svg{max-width:100%;height:auto}summary{cursor:pointer;margin:8px 0;font-weight:bold}h2{margin-top:28px}";

const METHOD: &str = "<h2>Method</h2><ul>\
<li>Knob test: rest at minimum, sweep 2 s, rest, jump down, jump up, rest at middle, wiggle 8 Hz. One recording for each knob.</li>\
<li>Residual: the output minus a prediction from the 16 samples before (Burg, refit every 11 ms). Tones and slow changes go away. Steps stay.</li>\
<li>Click: largest residual value in a 20 ms window. Zipper: level that 3 windows or more reach. Dropout: quietest window against the rests.</li>\
<li>Each window is compared with the rest at the nearest knob positions. dB is relative to the loudest rest.</li>\
<li>Device path: machine words pass the ColdFire filter (0.97/0.03 each block, 22 ms). Effect knobs and MIX are not filtered; \
update rate 30 Hz is assumed (not measured for a knob turn).</li>\
<li>dBFS: 0 dB is an amplitude of 1.0, so a full-scale sine reads -3 dB RMS. (AES17 takes that sine as 0 dB.)</li>\
<li>True peak and loudness: ITU-R BS.1770.</li>\
<li>THD+N: power outside the strongest tone against all power. Inharmonic: the same outside the harmonics. 0 to 24 kHz, no DC, unweighted.</li>\
<li>Idle noise: RMS, 0 to 24 kHz, unweighted. Channel separation: 997 Hz on one input, RMS of the other output against the fed one.</li>\
<li>(max): all knobs at maximum. ! marks a likely fault: added click from -50 dB, added zipper from -60 dB, dropout from -20 dB (added: 6 dB over rest), clipping, \
true peak over 0 dBTP, DC over -50 dBFS, no end of tail in 5 s, idle noise over -80 dBFS, growth over 6 dB, swapped or inverted channels, \
retrigger step 6 dB over the sound. These marks sort the page. They are not limits.</li></ul>";

const DECLARATIONS: &str = "<h2>Proposed declarations (not added)</h2><table>\
<tr><th>Declaration in module.toml</th><th>Use</th></tr>\
<tr><td><code>stepped = true</code> on a knob</td><td>Jump test only. Today: guessed from latched word or 16 positions or less.</td></tr>\
<tr><td><code>pitch = true</code> on a knob</td><td>A pitch change is wanted. Listed apart.</td></tr>\
<tr><td><code>neutral = { knob = value }</code></td><td>At this setting the output equals the input (effect) or is silent. Checked exactly.</td></tr>\
<tr><td><code>rough = [\"knob\"]</code> with a reason</td><td>Steps or aliasing are wanted. Shown, not counted.</td></tr>\
<tr><td><code>[dsp.spec]</code>: <code>tail_s</code>, <code>loudness_lu</code>, <code>true_peak_dbtp</code>, <code>thdn_db</code>, \
<code>inharmonic_db</code>, <code>idle_dbfs</code>, <code>separation_db</code></td><td>Level 4: the test fails when a value is missed \
or worse than in the last version.</td></tr></table>";

const REFERENCE: &str = "<h2>Recording needed for the Elektron reference</h2><ul>\
<li>Output at 48 kHz as float, left and right, from the tap before the stock amp envelope if possible.</li>\
<li>Knob position for each 32 samples, aligned to the audio within 5 ms.</li>\
<li>Sample ranges of each rest and each motion, and the note onsets.</li>\
<li>The same stimulus, knob course and positions as for our modules, and the knob moved through the real control path.</li>\
<li>A second render with the knob held is optional.</li></ul>";

const BLIND: &str = "<h2>Not measured</h2><ul>\
<li>Knobs named tune, pitch or shift are not counted: a new pitch looks like a fault. Dropout is not counted for struck sounds.</li>\
<li>DT2: the rig plays the sine sample two octaves down.</li>\
<li>Noise-like sounds hide faults. Not counted: click with a rest over -20 dB, zipper with a rest over -30 dB.</li>\
<li>The 50 ms after each note onset are not judged in the knob test.</li>\
<li>A wanted change (pitch, sample start, a fast timbre or notch change) counts like a fault. A forward and backward prediction cannot separate them: \
it also removes gain steps.</li>\
<li>Machines: output before the stock amp envelope, filter and effects.</li>\
<li>Two knobs at a time, velocity, modulation and p-locks are not tested.</li>\
<li>No listening test. No device or emulator recording.</li></ul>";

pub(super) fn page(runs: &[ModuleRun], options: BaselineOptions) -> String {
    let mut findings = String::new();
    let mut count = 0;
    for run in runs {
        for finding in &run.findings {
            findings.push_str(finding);
            count += 1;
        }
    }
    let rows = || runs.iter().flat_map(|r| &r.rows);
    let failed: String = runs
        .iter()
        .flat_map(|r| &r.failed)
        .map(|f| format!("<li>{f}</li>"))
        .collect();
    let mut times = String::new();
    for run in runs {
        let _ = write!(
            times,
            "<tr><td>{}</td><td>{:.0} s</td></tr>",
            run.id, run.seconds
        );
    }
    let path = match options.path {
        ParameterPath::Device => "Knob path: device.",
        ParameterPath::Raw => "Knob path: raw (rig only).",
    };
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>DSP baseline</title><style>{STYLE}</style>\
         <h1>DSP baseline</h1><p>{} modules on the SHARC rig{}. {path} {count} likely faults. No limits are set.</p>\
         <h2>Overview</h2>{}<h2>Likely faults</h2>{findings}<h2>All values</h2>\
         <details><summary>Knobs, worst first</summary>{}</details>\
         <details><summary>Stepped knobs (jump only)</summary>{}</details>\
         <details><summary>Other checks</summary>{}</details>\
         {METHOD}{DECLARATIONS}{REFERENCE}{BLIND}\
         {}<h2>Run time</h2><p>{} modules at a time, {} renders each.</p><table>{times}</table></html>",
        runs.len(),
        if options.quick { ", quick run" } else { "" },
        overview(runs),
        tables::knobs(rows().filter(|r| !r.stepped)),
        tables::knobs(rows().filter(|r| r.stepped)),
        tables::readings(runs.iter().flat_map(|r| &r.readings)),
        if failed.is_empty() {
            String::new()
        } else {
            format!("<h2>Not run</h2><ul>{failed}</ul>")
        },
        options.modules,
        options.jobs,
    )
}
