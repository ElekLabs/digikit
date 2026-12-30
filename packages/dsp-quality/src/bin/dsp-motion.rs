//! `dsp-motion [--out DIR] [MODULE ...]`: the DSP baseline of modules on the SHARC rig. It prints the verdict and the failures;
//! with `--out` it also writes the result as files. `--course` prints the course for a recorder of another target;
//! `--judge CAPTURES --out DIR` judges what it recorded.

use std::{env, path::PathBuf, process::ExitCode};

use dsp_quality::{BaselineOptions, Control, Format, Look, ParameterPath, ReportSet};

const USAGE: &str = "usage: dsp-motion [--out DIR [--emit json,html]] [--quick] [--raw] [--modules N] [--jobs N] [MODULE ...]
       dsp-motion --course
       dsp-motion --judge CAPTURES --out DIR";

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let (mut out, mut modules, mut options) = (None, Vec::new(), BaselineOptions::default());
    let (mut captures, mut emit) = (None, None);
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
            "--course" => {
                println!("{}", dsp_quality::recording_course());
                return Ok(());
            }
            "--judge" => captures = args.next().map(PathBuf::from),
            flag if flag.starts_with('-') => return Err(USAGE.into()),
            _ => modules.push(arg),
        }
    }
    let root = env::current_dir().map_err(|e| e.to_string())?;
    if let Some(captures) = captures {
        let out = out.ok_or(USAGE)?;
        let page = dsp_quality::report_page(&root);
        if let Err(why) = &page {
            eprintln!("dsp-motion: no captured.html. {why}");
        }
        let reference = dsp_quality::write_captured(&captures, &out, page.ok().as_deref())?;
        println!("{}", reference.display());
        return Ok(());
    }
    if emit.is_some() && out.is_none() {
        return Err(USAGE.into());
    }
    let reports = dsp_quality::run_baseline(&root, &modules, options, &Control::new())?;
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
