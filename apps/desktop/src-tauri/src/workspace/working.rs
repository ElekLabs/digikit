//! The working folder: where a saved workspace keeps work that is not saved yet, in the app's own folder (`<workspaces>/working/<id>`):
//! new blobs (DSP reports, a new card base) and the recovery copy of the document. The saved folder changes only at Save.
//! The unsaved slot is its own working folder.
use super::{
    document::{Document, newer, problem},
    location::Location,
};
use serde::Serialize;
use std::{fs, path::Path, time::UNIX_EPOCH};

/// The two places of a workspace that changes: where it is saved (a workspace folder, or the slot) and where its unsaved work goes.
/// For the slot they are one.
pub(super) struct Places {
    pub(super) saved: Location,
    pub(super) working: Location,
}

impl Places {
    /// The places of the workspace in `root`. The working folder is named by the id the document in `root` has (the id of a saved
    /// workspace does not change).
    pub(super) fn of(workspaces: &Path, slot: &Path, root: &Path) -> Result<Self, String> {
        let saved = Location::new(root.canonicalize().map_err(problem)?);
        if is_slot(slot, saved.root()) {
            return Ok(Self {
                working: saved.clone(),
                saved,
            });
        }
        let id = saved.read_document()?.id().to_string();
        let working = Location::working(workspaces, &id)?;
        Ok(Self { saved, working })
    }

    /// The places for a document the page holds: its id names the working folder.
    pub(super) fn for_document(
        workspaces: &Path,
        slot: &Path,
        root: &Path,
        document: &Document,
    ) -> Result<Self, String> {
        let saved = Location::new(root.canonicalize().map_err(problem)?);
        if is_slot(slot, saved.root()) {
            return Ok(Self {
                working: saved.clone(),
                saved,
            });
        }
        let working = Location::working(workspaces, document.id())?;
        Ok(Self { saved, working })
    }

    /// The places blobs are looked for, the working folder first (it holds what is newer).
    pub(super) fn search(&self) -> Vec<&Location> {
        if self.saved.root() == self.working.root() {
            vec![&self.saved]
        } else {
            vec![&self.working, &self.saved]
        }
    }
}

fn is_slot(slot: &Path, root: &Path) -> bool {
    slot.canonicalize().is_ok_and(|slot| slot == root)
}

/// Work found in the working folder that the saved folder does not have: when the working copy of the document was written and when the
/// saved one was (ms since the epoch).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Recovery {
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

/// The working copy of `saved`'s document, when there is one and it is newer than it (`newer`: card-only work counts) (an unreadable copy is none: the next write replaces it).
pub(super) fn recovery(
    working: &Location,
    saved: &Location,
    document: &Document,
) -> Option<Recovery> {
    if working.root() == saved.root() {
        return None;
    }
    let copy = working.read_document().ok()?;
    newer(document, &copy).then(|| Recovery {
        recovered_ms: written_ms(&working.document_file()),
        saved_ms: written_ms(&saved.document_file()),
    })
}

/// Delete a working folder (none is not an error).
pub(super) fn discard(working: &Location) -> Result<(), String> {
    match fs::remove_dir_all(working.root()) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(problem(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
