//! The recovery copy of a saved workspace: what the app writes while the workspace has edits that are not saved. The saved folder changes
//! only at Save; the copy lives in the app's own folder, keyed by the workspace id, and holds the document and the card overlay as they were
//! (the same files a save writes, without the base image). The unsaved slot has no copy: the slot is its own recovery.
use super::document::{Document, MANIFEST, problem};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// The recovery folder of the workspace `id`, under `parent`. An id that is not one plain folder name is refused: it comes from the page.
pub(super) fn folder(parent: &Path, id: &str) -> Result<PathBuf, String> {
    let plain = !id.is_empty()
        && id != "."
        && id != ".."
        && !id.contains(['/', '\\', ':'])
        && !id.chars().any(char::is_control);
    if !plain {
        return Err("invalid workspace id".into());
    }
    Ok(parent.join("recovery").join(id))
}

/// A recovery copy found for a workspace: its document and the times (ms since the epoch) it and the saved document were written.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Recovery {
    document: Document,
    recovered_ms: u64,
    saved_ms: u64,
}

fn written_ms(file: &Path) -> u64 {
    fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// The recovery copy in `recovery` for the saved workspace in `root`, or none (or an unreadable one: the next write replaces it).
pub(super) fn find(recovery: &Path, root: &Path) -> Option<Recovery> {
    let recovery = recovery.canonicalize().ok()?;
    let document = Document::open(&recovery).ok()?;
    Some(Recovery {
        document,
        recovered_ms: written_ms(&recovery.join(MANIFEST)),
        saved_ms: written_ms(&root.join(MANIFEST)),
    })
}

/// Make the recovered state usable in `root`: the overlays of the copy go into the workspace's card folder (where a mount finds them; the
/// document names one), and the recovered document is returned. The folder's document is not written: it reaches the folder at the next
/// save, and an overlay copied and not saved stays as an orphan.
pub(super) fn restore(recovery: &Path, root: &Path) -> Result<Document, String> {
    let recovery = recovery.canonicalize().map_err(problem)?;
    let document = Document::open(&recovery)?;
    let from = recovery.join("card");
    if from.is_dir() {
        let to = root.canonicalize().map_err(problem)?.join("card");
        fs::create_dir_all(&to).map_err(problem)?;
        for entry in fs::read_dir(&from).map_err(problem)? {
            let entry = entry.map_err(problem)?;
            let name = entry.file_name();
            if name.to_string_lossy().ends_with(".overlay")
                && entry.file_type().map_err(problem)?.is_file()
            {
                fs::copy(entry.path(), to.join(&name)).map_err(problem)?;
            }
        }
    }
    Ok(document)
}

/// Delete the recovery copy in `recovery` (none is not an error).
pub(super) fn discard(recovery: &Path) -> Result<(), String> {
    match fs::remove_dir_all(recovery) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(problem(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
