//! The working card of a workspace: a disposable folder with the card image (the base, linked or cloned) and the overlay the document names.
//! The saved running state is expanded into that folder as plain files for `firmware.load` by `resume_pair`, for the document as it is at each load.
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

/// What the mount command answers: the mounted card's image and where the firmware file is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Mount {
    card: PathBuf,
    firmware_path: PathBuf,
}

impl Mount {
    pub(super) fn new(card: PathBuf, firmware_path: PathBuf) -> Self {
        Self {
            card,
            firmware_path,
        }
    }
}

/// Whose card a mount folder holds: the workspace and the base image it was built from, as `mount` wrote them into the card's key.
#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct CardOwner {
    workspace: String,
    base: String,
}

impl CardOwner {
    /// The key of a card: this workspace on this base image.
    fn key(&self) -> String {
        format!("workbench:{}:{}", self.workspace, self.base)
    }

    fn of_key(key: &str) -> Option<Self> {
        let (workspace, base) = key.strip_prefix("workbench:")?.rsplit_once(':')?;
        Some(Self {
            workspace: workspace.into(),
            base: base.into(),
        })
    }

    /// The owner of the card mounted in `dir`, or none for a folder that is not a workspace mount.
    pub(super) fn read(dir: &Path) -> Option<Self> {
        dir.join(PRIVATE_CARD_MARKER).is_file().then_some(())?;
        Self::of_key(&fs::read_to_string(dir.join("card.key")).ok()?)
    }
}

pub(super) struct Mounted {
    pub(super) dir: TempDir,
    pub(super) image: PathBuf,
}

pub(super) fn find(places: &Places, blob: &Blob) -> Option<Vec<PathBuf>> {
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
            log::error!(target: "workspace", "no card image named {base_sha} in the working or saved folder");
            "Card image not found."
        })?
        .remove(0);
    let overlay = emulator
        .checkpoint()
        .map(|sha| {
            find(places, &Blob::Overlay(sha.into()))
                .map(|mut found| found.remove(0))
                .ok_or_else(|| {
                    log::error!(target: "workspace", "no card checkpoint {sha} in the working or saved folder");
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
    let owner = CardOwner {
        workspace: workspace.document.id().into(),
        base: base_sha.into(),
    };
    fs::write(dir.path().join("card.key"), owner.key()).map_err(problem)?;
    let used = emulator.resume().is_some();
    fs::write(
        dir.path().join(PRIVATE_CARD_MARKER),
        if overlay.is_some() || used {
            "used"
        } else {
            "fresh"
        },
    )
    .map_err(problem)?;
    if let Some(src) = overlay {
        fs::copy(src, dir.path().join("overlay.bin")).map_err(problem)?;
    }
    Ok(Mounted { dir, image })
}

/// The saved running state of the workspace's document, expanded into the mount folder `dir` as plain files for `firmware.load`. Only when the
/// document says to restore it, and its pair is found and readable: otherwise the card boots cold. The document is read as it is at this load,
/// so a Save that wrote a newer pair is the one the next load offers. The files replace the ones an earlier load read.
pub(super) fn resume_pair(
    workspace: &OpenWorkspace,
    places: &Places,
    dir: &Path,
) -> Result<Option<ResumePair>, String> {
    let emulator = workspace.document.emulator()?;
    let Some(resume) = emulator.resume().filter(|_| emulator.restore_checkpoint()) else {
        return Ok(None);
    };
    let token = resume.token();
    let Some(files) = find(places, &Blob::Snapshot(token.into())) else {
        log::warn!(target: "workspace", "the saved running state is missing, the card boots cold");
        return Ok(None);
    };
    Ok(expand_pair(dir, &files)
        .map_err(|e| {
            log::warn!(target: "workspace", "the saved running state is unreadable, the card boots cold: {e}")
        })
        .ok()
        .map(|(snap, dsp)| ResumePair {
            token: token.into(),
            main: resume.main().into(),
            core: resume.core().into(),
            snap,
            dsp,
        }))
}

fn expand_pair(dir: &Path, files: &[PathBuf]) -> Result<(PathBuf, PathBuf), String> {
    let (snap, dsp) = (dir.join("resume.snap"), dir.join("resume.snap.dsp"));
    gzip::expand(&files[0], &snap)?;
    gzip::expand(&files[1], &dsp)?;
    Ok((snap, dsp))
}

#[cfg(test)]
mod tests;
