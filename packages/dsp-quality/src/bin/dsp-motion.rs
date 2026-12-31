//! `dsp-motion [--out DIR] [MODULE ...]`: the DSP baseline of modules on the SHARC rig. Node makes the test plans from the
//! test files (`packages/dsp-test`); the rig plays and measures them. It prints the verdict and the failures; with `--out` it
//! also writes the result as files. `--course` prints the course for a recorder of another target;
//! `--judge CAPTURES --out DIR` judges what it recorded; `--judge CAPTURES --plans FILE` judges recorded plays of the cases
//! of test plans. `--tests` runs only the cases of the modules' own test files;
//! `--plans FILE` runs plans that are already made. `--tests --pin` also writes the pins of the cases that compare with one:
//! for each the sound and a plot in `out/dsp-pins`, and a report of what changed.

use std::{
    env,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

use dsp_quality::{
    BaselineOptions, Control, Declaration, Format, Look, ParameterPath, Pinned, ReportSet, TestPlan,
};

const USAGE: &str = "usage: dsp-motion [--out DIR [--emit json,html]] [--quick] [--raw] [--modules N] [--jobs N] [MODULE ...]
       dsp-motion --tests [--plans FILE] [--pin] MODULE ...
       dsp-motion --course
       dsp-motion --judge CAPTURES --out DIR
       dsp-motion --judge CAPTURES --plans FILE";

/// The plans that the test files make for `declared`.
fn plans(root: &Path, declared: &[Declaration], quick: bool) -> Result<Vec<TestPlan>, String> {
    let mut command = Command::new("node");
    command.arg(root.join("packages/dsp-test/src/cli.ts"));
    if quick {
        command.arg("--quick");
    }
    let mut child = command
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("node: {e}"))?;
    let input = serde_json::to_vec(declared).map_err(|e| e.to_string())?;
    // the planner reads all of it before it writes
    child
        .stdin
        .take()
        .ok_or("node has no input")?
        .write_all(&input)
        .map_err(|e| format!("node: {e}"))?;
    let out = child.wait_with_output().map_err(|e| format!("node: {e}"))?;
    if !out.status.success() {
        return Err("No test plan.".into());
    }
    dsp_quality::read_plans(&out.stdout)
}

/// Write each pin from the sound of its case. The pin writer prints the numbers and what differs from the pin it replaces.
fn write_pins(root: &Path, pins: &[Pinned]) -> Result<(), String> {
    if pins.is_empty() {
        return Err("No case of these modules compares with a pin.".into());
    }
    let out = root.join("out/dsp-pins");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    for pinned in pins {
        let name = pinned.pin.file_stem().ok_or("a pin has no name")?;
        let wav = out.join(name).with_extension("wav");
        std::fs::write(&wav, dsp_quality::mono_wav(&pinned.samples))
            .map_err(|e| format!("{}: {e}", wav.display()))?;
        println!("\n{}", pinned.pin.display());
        let status = Command::new("node")
            .arg(root.join("packages/sharc-rig-kit/src/pin-cli.ts"))
            .args(["write", "--rig", "--wav"])
            .arg(&wav)
            .arg("--pin")
            .arg(&pinned.pin)
            .arg("--plot")
            .arg(wav.with_extension("png"))
            .status()
            .map_err(|e| format!("node: {e}"))?;
        if !status.success() {
            return Err("A pin was not written.".into());
        }
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let (mut out, mut modules, mut options) = (None, Vec::new(), BaselineOptions::default());
    let (mut captures, mut emit, mut course) = (None, None, false);
    let (mut tests, mut pin, mut made) = (false, false, None);
    while let Some(arg) = args.next() {
        let mut number = || args.next().and_then(|n| n.parse().ok()).ok_or(USAGE);
        match arg.as_str() {
            "--jobs" => options.jobs = number()?,
            "--modules" => options.modules = number()?,
            "--out" => out = args.next().map(PathBuf::from),
            "--emit" => {
                let list = args.next().ok_or(USAGE)?;
                emit = Some(
                    list.split(',')
                        .map(Format::parse)
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            "--quick" => options.quick = true,
            "--raw" => options.path = ParameterPath::Raw,
            "--course" => course = true,
            "--tests" => tests = true,
            "--pin" => pin = true,
            "--plans" => made = Some(PathBuf::from(args.next().ok_or(USAGE)?)),
            "--judge" => captures = args.next().map(PathBuf::from),
            flag if flag.starts_with('-') => return Err(USAGE.into()),
            _ => modules.push(arg),
        }
    }
    let root = env::current_dir().map_err(|e| e.to_string())?;
    if course {
        let plans = plans(&root, &[dsp_quality::stock()], false)?;
        println!("{}", dsp_quality::recording_course(&plans)?);
        return Ok(());
    }
    // recorded plays of the cases of test plans
    if let (Some(captures), Some(plans)) = (&captures, &made) {
        let plans = dsp_quality::read_plans(
            &std::fs::read(plans).map_err(|e| format!("{}: {e}", plans.display()))?,
        )?;
        let found = dsp_quality::judge_cases(&root, captures, &plans)?;
        for line in found.lines() {
            println!("{line}");
        }
        return if found.passed() {
            Ok(())
        } else {
            Err("A recorded play failed.".into())
        };
    }
    if let Some(captures) = captures {
        let out = out.ok_or(USAGE)?;
        let page = dsp_quality::report_page(&root);
        if let Err(why) = &page {
            eprintln!("dsp-motion: no captured.html. {why}");
        }
        let plans = plans(&root, &[dsp_quality::stock()], false)?;
        let reference = dsp_quality::write_captured(&captures, &out, &plans, page.ok().as_deref())?;
        println!("{}", reference.display());
        return Ok(());
    }
    if emit.is_some() && out.is_none() {
        return Err(USAGE.into());
    }
    let control = Control::new();
    let plans = match made {
        Some(file) => dsp_quality::read_plans(
            &std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?,
        )?,
        None => {
            let declared = dsp_quality::declare(&root, &modules, options.quick, &control)?;
            plans(&root, &declared, options.quick)?
        }
    };
    if tests {
        if modules.is_empty() {
            return Err(USAGE.into());
        }
        let found = dsp_quality::run_cases(&root, &modules, &plans, options.jobs, &control)?;
        for line in found.lines() {
            println!("{line}");
        }
        if pin {
            return write_pins(&root, found.pins());
        }
        return if found.passed() {
            Ok(())
        } else {
            Err("A test of a module failed.".into())
        };
    }
    let reports = dsp_quality::run_baseline(&root, &modules, &plans, options, &control)?;
    for report in &reports {
        println!("{}", dsp_quality::text(report));
    }
    let Some(out) = out else { return Ok(()) };
    let asked = emit.is_some();
    let mut formats = emit.unwrap_or_else(|| vec![Format::Json, Format::Html]);
    let page = formats
        .contains(&Format::Html)
        .then(|| dsp_quality::report_page(&root));
    let template = match page {
        Some(Ok(page)) => Some(page),
        // the data is written even when the page is not built
        Some(Err(why)) if !asked => {
            eprintln!("dsp-motion: no baseline.html. {why}");
            formats.retain(|&format| format != Format::Html);
            None
        }
        Some(Err(why)) => return Err(why),
        None => None,
    };
    let set = ReportSet::new(reports);
    for path in
        dsp_quality::write_baseline(&set, &out, &formats, template.as_deref(), Look::default())?
    {
        println!("{}", path.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("dsp-motion: {message}");
            ExitCode::from(2)
        }
    }
}
