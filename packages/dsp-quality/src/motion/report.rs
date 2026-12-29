//! The page of a baseline run: every knob and motion sorted by its worst measure, the health at rest, and pictures and sound of
//! the worst and of a few clean takes.

use std::{
    collections::BTreeMap,
    fmt::Write,
    fs,
    ops::Range,
    path::{Path, PathBuf},
    time::Instant,
};

use patchkit_module::module::{LibrarySource, library_with};
use serde_json::json;

use super::{
    course::Motion,
    fx::FxSubject,
    machine::MachineSubject,
    picture::draw,
    run::{RestRow, Row, Take, run, take},
    subject::Subject,
};
use crate::{
    QualityModule,
    audio::wav,
    measure::{FLOOR_DB, rms, without},
    output::publish,
};

const WORST: usize = 10;
const CLEAN: usize = 3;
/// The excerpt the page holds of each example: 2 s around the worst place.
const EXCERPT: usize = 96_000;

struct Module {
    module: QualityModule,
    seconds: f64,
}

/// The modules named, or every machine and effect under `modules/` and in `PATCHKIT_MODULES`.
fn find(root: &Path, ids: &[String]) -> Result<Vec<QualityModule>, String> {
    let library = library_with(root, &LibrarySource::default(), false, Some(&[]))
        .map_err(|e| e.to_string())?;
    let extra: Vec<PathBuf> = std::env::var_os("PATCHKIT_MODULES")
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default();
    let mut all: Vec<String> = library
        .modules
        .iter()
        .filter(|m| {
            m.dir.starts_with(root.join("modules")) || extra.iter().any(|e| m.dir.starts_with(e))
        })
        .map(|m| m.manifest.module.id.clone())
        .collect();
    all.sort();
    let named = !ids.is_empty();
    let mut out = Vec::new();
    let wanted: Vec<String> = if named { ids.to_vec() } else { all };
    for id in wanted {
        match QualityModule::find(root, &id)? {
            Some(module) => out.push(module),
            None if named => return Err(format!("{id} has no machine or effect for the rig.")),
            None => {}
        }
    }
    Ok(out)
}

fn subject(module: &QualityModule, device: &str) -> Result<Box<dyn Subject>, String> {
    Ok(if module.is_machine() {
        Box::new(MachineSubject::load(module, device)?)
    } else {
        Box::new(FxSubject::load(module, device)?)
    })
}

/// Run the baseline and write `motion.html`, `motion.json` and `wav/` into `out`. `notes` is HTML put at the top of the page.
pub fn write_motion_report(
    root: &Path,
    ids: &[String],
    out: &Path,
    notes: Option<&Path>,
    threads: usize,
) -> Result<PathBuf, String> {
    fs::create_dir_all(out.join("wav")).map_err(|e| format!("{}: {e}", out.display()))?;
    let (mut rows, mut resting, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    let mut modules = Vec::new();
    for module in find(root, ids)? {
        let started = Instant::now();
        for device in module.devices().to_vec() {
            match subject(&module, &device)
                .and_then(|s| run(s.as_ref(), module.id(), &device, threads))
            {
                Ok((r, q)) => {
                    rows.extend(r);
                    resting.extend(q);
                }
                Err(error) => failed.push(format!("{} on {device}: {error}", module.id())),
            }
        }
        let seconds = started.elapsed().as_secs_f64();
        eprintln!("{}: {seconds:.1} s", module.id());
        modules.push(Module { module, seconds });
    }
    let mut examples = String::new();
    for (index, (row, clean)) in choose(&rows).into_iter().enumerate() {
        let module = &modules
            .iter()
            .find(|m| m.module.id() == row.module)
            .ok_or("a row without its module")?
            .module;
        let taken = take(subject(module, &row.device)?.as_ref(), row)?;
        examples.push_str(&example(out, index, row, clean, &taken)?);
    }
    let notes = match notes {
        Some(file) => fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?,
        None => String::new(),
    };
    let times: Vec<(String, f64)> = modules
        .iter()
        .map(|m| (m.module.id().to_string(), m.seconds))
        .collect();
    let data = json!({ "takes": rows, "rest": resting, "failed": failed, "seconds": times });
    let data = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
    let write = |name: &str, bytes: &[u8]| {
        let path = out.join(name);
        publish(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok::<_, String>(path)
    };
    write("motion.json", &data)?;
    write(
        "motion.html",
        page(&rows, &resting, &failed, &times, &notes, &examples).as_bytes(),
    )
}

/// The ten worst knobs and three clean ones.
fn choose(rows: &[Row]) -> Vec<(&Row, bool)> {
    let mut sorted: Vec<&Row> = rows.iter().filter(|r| r.unjudged().is_none()).collect();
    sorted.sort_by(|a, b| b.severity().total_cmp(&a.severity()));
    let mut out: Vec<(&Row, bool)> = Vec::new();
    for row in sorted
        .iter()
        .filter(|r| !r.stepped && r.severity() > FLOOR_DB)
    {
        if out.len() < WORST
            && !out
                .iter()
                .any(|(o, _)| o.module == row.module && o.knob == row.knob)
        {
            out.push((row, false));
        }
    }
    let worst: Vec<(&str, &str)> = out
        .iter()
        .map(|(o, _)| (o.module.as_str(), o.knob.as_str()))
        .collect();
    let mut clean: Vec<&Row> = sorted
        .into_iter()
        .filter(|r| {
            !worst.contains(&(r.module.as_str(), r.knob.as_str()))
                && r.kind == Motion::Sweep
                && !r.stepped
                && r.faults.is_some_and(|f| {
                    // a take whose sound hides faults is no example of a clean one
                    f.click.rest_db < -40.0
                        && f.click.excess_db() < 3.0
                        && f.zipper.excess_db() < 3.0
                })
        })
        .collect();
    // the ones whose knob changes the sound most say most
    clean.sort_by(|a, b| b.change_db.total_cmp(&a.change_db));
    for row in clean {
        let taken = out.iter().filter(|(_, clean)| *clean).count();
        if taken < CLEAN && !out.iter().any(|(o, c)| *c && o.module == row.module) {
            out.push((row, true));
        }
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let word = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |w, (i, &b)| w | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(DIGITS[(word >> (18 - 6 * i)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

fn example(
    out: &Path,
    index: usize,
    row: &Row,
    clean: bool,
    take: &Take,
) -> Result<String, String> {
    let motion: Vec<Range<usize>> = take
        .course
        .motions
        .iter()
        .filter(|(kind, _)| *kind == row.kind)
        .map(|(_, range)| range.clone())
        .collect();
    let measured = without(&motion, &take.onsets);
    let worst = measured
        .iter()
        .flat_map(Clone::clone)
        .max_by(|&a, &b| take.residual[a].abs().total_cmp(&take.residual[b].abs()))
        .unwrap_or(0);
    let reference = without(&take.course.rest, &take.onsets)
        .into_iter()
        .map(|r| rms(&take.moving[r]))
        .fold(1e-9, f64::max);
    let from = worst
        .saturating_sub(EXCERPT / 2)
        .min(take.moving.len().saturating_sub(EXCERPT));
    let part = from..(from + EXCERPT).min(take.moving.len());
    let left: Vec<f32> = take.residual.iter().map(|v| v * 10.0).collect();
    let slug = format!(
        "{:02}-{}-{}-{}",
        index + 1,
        row.module.replace('/', "-"),
        row.knob.split(' ').next().unwrap_or_default(),
        row.motion.replace(' ', "-")
    );
    let mut players = String::new();
    for (name, label, samples) in [
        ("still", "knob held still", &take.still),
        ("moving", "knob moving", &take.moving),
        ("left", "what is left, 20 dB louder", &left),
    ] {
        let path = out.join("wav").join(format!("{slug}-{name}.wav"));
        publish(&path, &wav(samples, 1)).map_err(|e| format!("{}: {e}", path.display()))?;
        let _ = write!(
            players,
            r#"<figure><figcaption>{label}</figcaption><audio controls preload="none" src="data:audio/wav;base64,{}"></audio></figure>"#,
            base64(&wav(&samples[part.clone()], 1))
        );
    }
    let faults = row.faults.ok_or("an example without measures")?;
    Ok(format!(
        "<section id=\"ex{n}\"><h3>{n}. {kind}: {module} &middot; {knob} &middot; {motion} &middot; {stimulus} &middot; {device}</h3>\
         <p>click {cm:.0} dB (rest {cr:.0}), zipper {zm:.0} dB (rest {zr:.0}), the knob changes the sound by {change:.0} dB. \
         Players hold {start:.1} to {end:.1} s; full takes: wav/{slug}-*.wav</p><div class=\"players\">{players}</div>{picture}</section>",
        n = index + 1,
        kind = if clean { "clean" } else { "worst" },
        module = row.module,
        knob = row.knob,
        motion = row.motion,
        stimulus = row.stimulus,
        device = row.device,
        cm = faults.click.moving_db,
        cr = faults.click.rest_db,
        zm = faults.zipper.moving_db,
        zr = faults.zipper.rest_db,
        change = row.change_db,
        start = part.start as f64 / 48_000.0,
        end = part.end as f64 / 48_000.0,
        picture = draw(take, &measured, reference, worst),
    ))
}

/// The worst take of every (module, knob, motion) of `rows`, worst first.
fn grouped<'a>(rows: impl Iterator<Item = &'a Row>) -> Vec<&'a Row> {
    let mut worst: BTreeMap<(&str, &str, Motion), &Row> = BTreeMap::new();
    for row in rows {
        let key = (row.module.as_str(), row.knob.as_str(), row.kind);
        let better = worst.get(&key).is_none_or(|held| {
            (row.unjudged().is_none(), row.severity(), row.change_db)
                > (held.unjudged().is_none(), held.severity(), held.change_db)
        });
        if better {
            worst.insert(key, row);
        }
    }
    let mut out: Vec<&Row> = worst.into_values().collect();
    out.sort_by(|a, b| {
        (b.unjudged().is_none(), b.severity())
            .partial_cmp(&(a.unjudged().is_none(), a.severity()))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

fn table(rows: &[&Row]) -> String {
    let mut out = String::from(
        "<table><tr><th>module</th><th>knob</th><th>motion</th><th>click dB</th><th>added</th><th>zipper dB</th><th>added</th>\
         <th>rest click dB</th><th>change dB</th><th>worst on</th></tr>",
    );
    for row in rows {
        let cells = match (row.unjudged(), row.faults) {
            (None, Some(f)) => format!(
                "<td>{:.0}</td><td>{:+.0}</td><td>{:.0}</td><td>{:+.0}</td><td>{:.0}</td><td>{:.0}</td>",
                f.click.moving_db,
                f.click.excess_db(),
                f.zipper.moving_db,
                f.zipper.excess_db(),
                f.click.rest_db,
                row.change_db
            ),
            (why, _) => format!("<td colspan=\"6\">{}</td>", why.unwrap_or_default()),
        };
        let _ = write!(
            out,
            "<tr><td>{}</td><td>{}</td><td>{}</td>{cells}<td>{}, {}{}</td></tr>",
            row.module,
            row.knob,
            row.motion,
            row.device,
            row.stimulus,
            if row.struck { ", struck" } else { "" }
        );
    }
    out.push_str("</table>");
    out
}

fn page(
    rows: &[Row],
    resting: &[RestRow],
    failed: &[String],
    times: &[(String, f64)],
    notes: &str,
    examples: &str,
) -> String {
    let continuous = grouped(rows.iter().filter(|r| !r.stepped));
    let stepped = grouped(rows.iter().filter(|r| r.stepped));
    let mut rest = String::from(
        "<table><tr><th>module</th><th>device</th><th>sound</th><th>level dBFS</th><th>peak dBFS</th><th>clipped</th>\
         <th>DC dB</th><th>after the end dBFS</th></tr>",
    );
    for r in resting {
        let _ = write!(
            rest,
            "<tr><td>{}</td><td>{}</td><td>{}{}</td><td>{:.1}</td><td>{:.1}</td><td>{}</td><td>{:.0}</td><td>{:.0}</td></tr>",
            r.module,
            r.device,
            r.stimulus,
            if r.held { "" } else { " (struck every 0.25 s)" },
            r.rest.level_dbfs,
            r.rest.peak_dbfs,
            r.rest.clipped,
            r.rest.dc_db,
            r.rest.tail_dbfs
        );
    }
    rest.push_str("</table>");
    let failed: String = failed.iter().map(|f| format!("<li>{f}</li>")).collect();
    let times: String = times
        .iter()
        .map(|(module, s)| format!("<li>{module}: {s:.0} s</li>"))
        .collect();
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>DSP motion baseline</title><style>\
         body{{font:13px sans-serif;margin:24px;color:#222;background:#fff;max-width:1120px}}table{{border-collapse:collapse}}\
         td,th{{border:1px solid #ccc;padding:2px 8px;text-align:right}}td:nth-child(-n+3),th{{text-align:left}}\
         .players{{display:flex;gap:16px}}figure{{margin:4px 0}}</style>\
         <h1>DSP motion baseline</h1>{notes}{METHOD}\
         <h2>Knobs, worst first</h2>{}<h2>Knobs of choices (listed apart, jump only)</h2>{}\
         <h2>At rest, at the defaults</h2>{rest}<h2>Not run</h2><ul>{failed}</ul>\
         <h2>Pictures and sound</h2>{examples}<h2>Time of a run</h2><ul>{times}</ul></html>",
        table(&continuous),
        table(&stepped),
    )
}

const METHOD: &str = "<h2>How to read</h2><p>Each take is one recording: the knob rests at its minimum, sweeps up in 2 s, \
rests at the maximum, jumps down and up, rests in the middle and wiggles over its whole range at 8 Hz. The sound is predicted \
sample by sample from the 16 samples before it, with a fit renewed every 11 ms (Burg), so tones and their slow change vanish and \
steps stay (Godsill and Rayner, <i>Digital Audio Restoration</i>, 1998, ch. 5; Vaseghi and Rayner 1990; Esquef, Karjalainen and \
V&auml;lim&auml;ki 2002). <b>Click</b>: the largest single value of what is left while the knob moves. <b>Zipper</b>: its middle \
20 ms window, which one click cannot raise. Both in dB against the loudest resting signal; <b>added</b>: how far above the same \
measure at the rests. The table is ordered by the level of whatever the movement adds by 6 dB or more; that 6 dB orders the \
table and is no limit. <b>change</b>: the exact difference to a render with the knob held, so it shows whether the knob did \
anything. A high <b>rest click</b> (above about -20 dB) means the sound itself is noise or sharp edges, which hides faults: \
such a row says little. A note that dies away, or whose \
knob does nothing while it is held, is <b>struck</b> again every 0.25 s; the 50 ms after each strike are not judged, so a knob that \
is only read when a note starts shows no fault. A machine's output is taken before the stock amp envelope.</p>";
