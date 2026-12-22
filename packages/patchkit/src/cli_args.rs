//! The command-line arguments that both programs of patchkit read (`patchkit` and `patchkit-tools`): the repository root, the value
//! of a `--flag VALUE` pair and the module library the `--manifest`, `--modules-dir` and `--trace` flags name.

use crate::error::{Error, Result};
use crate::module::LibrarySource;
use std::path::PathBuf;

pub fn find_root(given: Option<String>) -> PathBuf {
    if let Some(g) = given {
        return PathBuf::from(g);
    }
    let mut d = std::env::current_dir().unwrap_or_default();
    loop {
        if d.join("ports").is_dir() {
            return d;
        }
        if !d.pop() {
            return std::env::current_dir().unwrap_or_default();
        }
    }
}

pub fn flag(rest: &[String], name: &str) -> Option<String> {
    rest.iter()
        .position(|a| a == name)
        .and_then(|i| rest.get(i + 1).cloned())
}

/// The `--manifest`, `--modules-dir` and `--trace` flags. A `--manifest` without a path is an error only in `selected_source`.
pub fn library_source(rest: &[String]) -> LibrarySource {
    let mut manifests = vec![];
    for (i, arg) in rest.iter().enumerate() {
        if arg == "--manifest"
            && let Some(path) = rest.get(i + 1).filter(|p| !p.starts_with('-'))
        {
            manifests.push(PathBuf::from(path));
        }
    }
    LibrarySource {
        manifests,
        modules_dirs: flag(rest, "--modules-dir")
            .into_iter()
            .map(PathBuf::from)
            .collect(),
        trace: rest.iter().any(|a| a == "--trace"),
    }
}

/// `library_source`; refuses a `--manifest` without a path (for `selected_library`).
pub fn selected_source(rest: &[String]) -> Result<LibrarySource> {
    for (i, arg) in rest.iter().enumerate() {
        if arg == "--manifest" && rest.get(i + 1).is_none_or(|p| p.starts_with('-')) {
            return Err(Error("--manifest requires a path".into()));
        }
    }
    Ok(library_source(rest))
}
