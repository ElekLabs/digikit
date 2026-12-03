//! The window layout of a workspace (`layout.json` in its folder): where the dock and the inspector are. It belongs to the page's own
//! view of the workspace, not to the document: it is written alone, never by `persist`, and never counts as an edit. The page sends and
//! receives the JSON as it likes; this side checks that it is JSON of a sane size and writes it atomically.
use super::document::{LEGACY_MANIFEST, MANIFEST, problem};
use serde_json::Value;
use std::{fs, io::Write, path::Path};
use tempfile::Builder;

/// The file in the workspace folder. `persist` keeps it (persist/sweep.rs).
pub(super) const LAYOUT: &str = "layout.json";
const PART_PREFIX: &str = "layout-";
const PART_SUFFIX: &str = ".part";
/// The name pattern of the temp file `write` makes: a write that stopped leaves one (the sweep of `persist` takes it once it is old).
pub(super) fn is_part(name: &str) -> bool {
    name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX)
}
/// A layout is a few hundred bytes; this is a guard against a page that sends something else.
const MAX_BYTES: usize = 64 * 1024;

/// The layout of the workspace in `root`; none when there is no file, or it is not JSON (the page then uses its default).
pub(super) fn read(root: &Path) -> Result<Option<Value>, String> {
    let file = root.join(LAYOUT);
    // a link is not ours to follow out of the folder
    match fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() && meta.len() <= MAX_BYTES as u64 => {}
        _ => return Ok(None),
    }
    let bytes = fs::read(&file).map_err(problem)?;
    Ok(serde_json::from_slice(&bytes).ok())
}

/// Replace the layout of the workspace in `root`: a temp file next to it, fsynced, renamed. The temp name must not start with `.tmp`:
/// that prefix is what the sweep of `persist` takes for a leftover, and a write in progress must not lose it.
pub(super) fn write(root: &Path, layout: &Value) -> Result<(), String> {
    if !root.join(MANIFEST).is_file() && !root.join(LEGACY_MANIFEST).is_file() {
        return Err("not a workspace folder".into());
    }
    let bytes = serde_json::to_vec_pretty(layout).map_err(problem)?;
    if bytes.len() > MAX_BYTES {
        return Err("the layout is too large".into());
    }
    let mut temp = Builder::new()
        .prefix(PART_PREFIX)
        .suffix(PART_SUFFIX)
        .tempfile_in(root)
        .map_err(problem)?;
    temp.write_all(&bytes).map_err(problem)?;
    temp.as_file().sync_all().map_err(problem)?;
    temp.persist(root.join(LAYOUT))
        .map_err(|e| problem(e.error))?;
    Ok(())
}

/// Save As: the new folder starts with the layout of the old one (none: nothing to copy).
pub(super) fn copy(from: &Path, to: &Path) -> Result<(), String> {
    match read(from)? {
        Some(layout) => write(to, &layout),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
