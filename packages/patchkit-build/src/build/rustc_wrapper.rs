//! The rustc wrapper of the ColdFire Rust build: the same `-C metadata` on every host.
//!
//! Cargo folds the host triple into `-C metadata` (through `rustc -vV` and through host-kind units such as the build script of
//! `compiler_builtins`), and rustc derives symbol hashes and the order of generated data from it. The same sources then give other
//! object bytes on an x86_64 Linux runner than on an aarch64 Mac. The wrapper replaces `-C metadata` of a target unit with a hash of what
//! names the unit (crate, package version, flags, the names of its dependencies), none of it a path or a host fact. The debug-info level is
//! not part of the name: the side build of `patchkit lines` asks for line tables and must give the symbols (and so the section names) of the
//! shipped object, or none of its sections matches. `-C extra-filename`
//! stays: cargo looks for its output by that name.
//!
//! `patchkit` is its own wrapper: [`wrapper_exe`] names the binary and [`ENV_FLAG`] tells it, in [`dispatch`], that cargo called it as
//! `RUSTC_WRAPPER`. Units of the host (build scripts, no `--target`) also lose `COMPILER_PATH`, which the code generator needs for the
//! ColdFire assembler but which would make the host link pick up the ColdFire `ld`.

use crate::error::*;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

/// Names what [`rewrite`] does: a part of the cargo target dir, so a change of the rewrite starts from fresh units. Raise it with every change of `rewrite`.
pub const GENERATION: u32 = 1;

/// Set on the one cargo run that uses the wrapper.
pub const ENV_FLAG: &str = "PATCHKIT_RUSTC_WRAPPER";

/// What cargo tells rustc about the package of the unit (environment of the call).
#[derive(Clone, Debug, Default)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub crate_name: String,
}

impl Package {
    fn from_env() -> Package {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        Package {
            name: var("CARGO_PKG_NAME"),
            version: var("CARGO_PKG_VERSION"),
            crate_name: var("CARGO_CRATE_NAME"),
        }
    }
}

/// The arguments of a rustc call with `-C metadata` replaced. A call that is not the compile of a target unit (no crate name, no
/// metadata, or no `--target`: a probe or a host unit) is returned as it is.
pub fn rewrite(args: &[String], pkg: &Package) -> Vec<String> {
    let has = |f: &str| args.iter().any(|a| a == f);
    let metadata = |a: &String| a.starts_with("metadata=");
    if !has("--crate-name") || !args.iter().any(metadata) || !has("--target") {
        return args.to_vec();
    }
    let mut keep: Vec<&str> = vec![];
    let mut externs: Vec<&str> = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let next = args.get(i + 1).map(String::as_str).unwrap_or("");
        match a {
            "-C" if ["metadata=", "extra-filename=", "debuginfo="]
                .iter()
                .any(|k| next.starts_with(k)) =>
            {
                i += 2
            }
            "--out-dir" | "-L" | "--target" | "--emit" => i += 2,
            "--extern" => {
                externs.push(next.split('=').next().unwrap_or(""));
                i += 2;
            }
            _ if a.starts_with("-Zcodegen-backend")
                || a.starts_with("--error-format")
                || a.starts_with("--json")
                || a.starts_with("-Cdebuginfo=")
                || a.ends_with(".rs") =>
            {
                i += 1
            }
            _ => {
                keep.push(a);
                i += 1;
            }
        }
    }
    externs.sort_unstable();
    let mut h = Sha256::new();
    let mut field = |s: &str| {
        h.update((s.len() as u64).to_le_bytes());
        h.update(s.as_bytes());
    };
    for s in keep.iter().chain(&externs) {
        field(s);
    }
    field(&pkg.name);
    field(&pkg.version);
    field(&pkg.crate_name);
    let digest = h.finalize();
    let id: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    args.iter()
        .map(|a| {
            if metadata(a) {
                format!("metadata={id}")
            } else {
                a.clone()
            }
        })
        .collect()
}

/// The binary cargo calls as `RUSTC_WRAPPER`: this process when it is `patchkit`, else the `patchkit` beside it (a test or tool binary
/// in `deps/` finds the one one level up).
pub fn wrapper_exe() -> Result<PathBuf> {
    let me = std::env::current_exe().map_err(|e| err!("current_exe: {e}"))?;
    if me.file_stem().is_some_and(|s| s == "patchkit") {
        return Ok(me);
    }
    let dir = me.parent().unwrap_or(&me);
    [dir.join("patchkit"), dir.join("../patchkit")]
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| err!("no patchkit binary beside {}: build it first", me.display()))
}

/// For `main` of patchkit, before anything else: when cargo called this process as the rustc wrapper, run rustc and never return.
pub fn dispatch() {
    if std::env::var_os(ENV_FLAG).is_none() {
        return;
    }
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some((rustc, args)) = argv.split_first() else {
        eprintln!("patchkit: rustc wrapper called without a compiler");
        std::process::exit(2);
    };
    let args = rewrite(args, &Package::from_env());
    let mut cmd = std::process::Command::new(rustc);
    cmd.args(&args);
    if !args.iter().any(|a| a == "--target") {
        cmd.env_remove("COMPILER_PATH");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let e = cmd.exec();
        eprintln!("patchkit: {rustc}: {e}");
        std::process::exit(127);
    }
    #[cfg(not(unix))]
    {
        let s = cmd.status().map(|s| s.code().unwrap_or(1));
        std::process::exit(s.unwrap_or(127));
    }
}

#[cfg(test)]
mod tests;
