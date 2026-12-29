//! `dsp-motion --out DIR [MODULE ...]`: the motion baseline of modules on the SHARC rig.

use std::{env, path::PathBuf, process::ExitCode};

const USAGE: &str = "usage: dsp-motion --out DIR [--jobs N] [--notes FILE.html] [MODULE ...]";

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let (mut out, mut notes, mut modules) = (None, None, Vec::new());
    let mut threads = 4;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next().map(PathBuf::from),
            "--notes" => notes = args.next().map(PathBuf::from),
            "--jobs" => threads = args.next().and_then(|n| n.parse().ok()).ok_or(USAGE)?,
            flag if flag.starts_with('-') => return Err(USAGE.into()),
            _ => modules.push(arg),
        }
    }
    let out = out.ok_or(USAGE)?;
    let root = env::current_dir().map_err(|e| e.to_string())?;
    let page = dsp_quality::write_motion_report(&root, &modules, &out, notes.as_deref(), threads)?;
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
