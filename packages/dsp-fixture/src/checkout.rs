//! Checkout paths and module IDs the fixtures and the report folders share.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const RUNS: &str = "out/runs";
/// The largest report the workbench reads or a fixture publishes.
pub const REPORT_LIMIT: u64 = 4 * 1024 * 1024;

pub fn valid_module_id(module: &str) -> bool {
    let valid_part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
    };
    module
        .split_once('/')
        .is_some_and(|(author, name)| valid_part(author) && valid_part(name))
}

pub fn require_directory(dir: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(dir)?.is_dir() || fs::canonicalize(dir)? != dir {
        return Err(io::Error::other(format!(
            "{} must be a regular directory inside the checkout.",
            dir.display()
        )));
    }
    Ok(())
}

/// The canonical path of `dir`, which must be a directory: a link is followed once, here.
pub fn canonical_directory(dir: &Path) -> io::Result<PathBuf> {
    let dir = fs::canonicalize(dir)?;
    require_directory(&dir)?;
    Ok(dir)
}

/// `out/runs`, made first when `create`, with a link (a lane's `out`) followed once, here.
/// The result is the canonical directory; callers confine run folders to it.
pub fn runs_directory(root: &Path, create: bool) -> io::Result<PathBuf> {
    let out = root.join("out");
    let runs = root.join(RUNS);
    if create {
        for dir in [&out, &runs] {
            match fs::create_dir(dir) {
                Ok(()) => (),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e),
            }
        }
    }
    canonical_directory(&runs)
}

#[cfg(test)]
mod tests;
