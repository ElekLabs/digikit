//! `dsp-motion --out DIR [MODULE ...]`: the DSP baseline of modules on the SHARC rig. `--course` prints the course for a recorder
//! of another target; `--judge CAPTURES --out DIR` judges what it recorded.

use std::{env, path::PathBuf, process::ExitCode};

use dsp_quality::{BaselineOptions, ParameterPath};

const USAGE: &str =
    "usage: dsp-motion --out DIR [--quick] [--raw] [--modules N] [--jobs N] [MODULE ...]
       dsp-motion --course
       dsp-motion --judge CAPTURES --out DIR";

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let (mut out, mut modules, mut options) = (None, Vec::new(), BaselineOptions::default());
    let mut captures = None;
    while let Some(arg) = args.next() {
        let mut number = || args.next().and_then(|n| n.parse().ok()).ok_or(USAGE);
        match arg.as_str() {
            "--jobs" => options.jobs = number()?,
            "--modules" => options.modules = number()?,
            "--out" => out = args.next().map(PathBuf::from),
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
    let out = out.ok_or(USAGE)?;
    if let Some(captures) = captures {
        let reference = dsp_quality::write_captured(&captures, &out)?;
        println!("{}", reference.display());
        return Ok(());
    }
    let root = env::current_dir().map_err(|e| e.to_string())?;
    let page = dsp_quality::write_baseline(&root, &modules, &out, options)?;
    println!("{}", page.display());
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
