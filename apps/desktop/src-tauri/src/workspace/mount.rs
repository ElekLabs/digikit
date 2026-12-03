//! The working card of a workspace: a disposable folder with the card image (the base, linked or cloned), the overlay the document names
//! and, when the document has a saved running state to restore, the snapshot pair expanded to plain files for `firmware.load`.
use super::{blob::Blob, bundle::OpenWorkspace, document::problem, gzip, sparse, working::Places};
use digi_control::cards::PRIVATE_CARD_MARKER;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

/// The snapshot pair as `firmware.load {resume_pair}` takes it: the token, the MAIN and core it was saved on, and the two plain files.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ResumePair {
    token: String,
    main: String,
    core: String,
    pub(super) snap: PathBuf,
    pub(super) dsp: PathBuf,
}

pub(super) struct Mounted {
    pub(super) dir: TempDir,
    pub(super) image: PathBuf,
    pub(super) pair: Option<ResumePair>,
}

fn find(places: &Places, blob: &Blob) -> Option<Vec<PathBuf>> {
    places.search().into_iter().find_map(|at| at.find(blob))
}

/// Mount the card the workspace's document describes. The base and the overlay are found in the working folder first, then in the saved
/// folder. The controller writes the card's resume key when it imports the pair; the mount does not.
pub(super) fn mount(workspace: &OpenWorkspace, places: &Places) -> Result<Mounted, String> {
    let emulator = workspace.document.emulator()?;
    let base_sha = emulator
        .base_sha256()
        .ok_or("the workspace has no base card hash")?;
    let base = find(places, &Blob::Base(base_sha.into()))
        .ok_or_else(|| {
            eprintln!("workspace: no card image named {base_sha} in the working or saved folder");
            "Card image not found."
        })?
        .remove(0);
    let overlay = emulator
        .checkpoint()
        .map(|sha| {
            find(places, &Blob::Overlay(sha.into()))
                .map(|mut found| found.remove(0))
                .ok_or_else(|| {
                    eprintln!("workspace: no card checkpoint {sha} in the working or saved folder");
                    "Card checkpoint not found."
                })
        })
        .transpose()?;
    let dir = tempfile::Builder::new()
        .prefix("digikit-mount-")
        .tempdir()
        .map_err(problem)?;
    let image = dir.path().join("card.img");
    if fs::hard_link(&base, &image).is_err() {
        sparse::copy(&base, &image).map_err(problem)?;
    }
    // The card's identity is its content (this workspace on this base image), not where or when it was mounted: the controller keys its
    // saved states by it, so a remount in another folder finds the state a checkpoint saved.
    let key = format!("workbench:{}:{base_sha}", workspace.document.id());
    fs::write(dir.path().join("card.key"), key).map_err(problem)?;
    let resume = emulator.live_resume();
    fs::write(
        dir.path().join(PRIVATE_CARD_MARKER),
        if overlay.is_some() || resume.is_some() {
            "used"
        } else {
            "fresh"
        },
    )
    .map_err(problem)?;
    if let Some(src) = overlay {
        fs::copy(src, dir.path().join("overlay.bin")).map_err(problem)?;
    }
    // the saved running state is offered to the load only when the document says to restore it
    let pair = resume
        .filter(|_| emulator.restore_checkpoint())
        .and_then(|resume| {
            let files = find(places, &Blob::Snapshot(resume.token().into()));
            let Some(files) = files else {
                eprintln!("workspace: the saved running state is missing, the card boots cold");
                return None;
            };
            expand_pair(dir.path(), &files)
                .map_err(|e| {
                    eprintln!(
                        "workspace: the saved running state is unreadable, the card boots cold: {e}"
                    )
                })
                .ok()
                .map(|(snap, dsp)| ResumePair {
                    token: resume.token().into(),
                    main: resume.main().into(),
                    core: resume.core().into(),
                    snap,
                    dsp,
                })
        });
    Ok(Mounted { dir, image, pair })
}

fn expand_pair(dir: &Path, files: &[PathBuf]) -> Result<(PathBuf, PathBuf), String> {
    let (snap, dsp) = (dir.join("resume.snap"), dir.join("resume.snap.dsp"));
    gzip::expand(&files[0], &snap)?;
    gzip::expand(&files[1], &dsp)?;
    Ok((snap, dsp))
}

#[cfg(test)]
mod tests;
