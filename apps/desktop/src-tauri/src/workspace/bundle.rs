//! Portable bundle IO. No dialogs, window lifecycle or UI state.
use super::{
    document::{Document, Firmware, problem},
    location::Location,
    resume::{Deadline, Declined, ResumePoint},
    working::Recovery,
};
use digi_control::firmware::sha256_hex;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(test)]
pub(in crate::workspace) mod tests;

/// A workspace as read from a location: its folder and its document. `recovery` is set by an open that found work in the working folder.
#[derive(Serialize)]
pub(crate) struct OpenWorkspace {
    pub(super) root: PathBuf,
    pub(super) document: Document,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) recovery: Option<Recovery>,
    /// The document named a saved running state (`resume`) that is nowhere to be found, so the open dropped it: the next start is cold.
    #[serde(
        rename = "checkpointDropped",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub(super) checkpoint_dropped: bool,
}

impl OpenWorkspace {
    pub(super) fn new(root: PathBuf, document: Document) -> Self {
        Self {
            root,
            document,
            recovery: None,
            checkpoint_dropped: false,
        }
    }
}

pub(super) fn read(root: &Path) -> Result<OpenWorkspace, String> {
    let root = root.canonicalize().map_err(problem)?;
    let document = Document::open(&root)?;
    Ok(OpenWorkspace::new(root, document))
}

/// `read` for the open of a workspace: a document from before the base hash gets it now, hashing the base card once. Nothing is
/// written: the folder changes only at Save, which names the base by this hash. Only an open hashes the base: a save never does.
#[cfg(test)]
pub(super) fn open(root: &Path) -> Result<OpenWorkspace, String> {
    open_at(&Location::new(root))
}

/// `open` of a location (a document that names no base gets the content hash of its legacy base file).
pub(super) fn open_at(location: &Location) -> Result<OpenWorkspace, String> {
    let mut workspace = read(location.root())?;
    let document = &mut workspace.document;
    if let Ok(emulator) = document.emulator_mut()
        && emulator.base_sha256().is_none()
        && let Some(hash) = location.legacy_base_sha256()
    {
        emulator.set_base_sha256(Some(hash.map_err(problem)?));
    }
    Ok(workspace)
}

/// SHA-256 of a file, read in blocks (a card image is large).
pub(super) fn file_sha256(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut block = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut block)?;
        if n == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&block[..n]);
    }
}

pub(super) fn identify(
    path: PathBuf,
    runtime: bool,
    dsp: bool,
) -> Result<(Firmware, String, Vec<u8>), String> {
    let path = path.canonicalize().map_err(problem)?;
    let bytes = fs::read(&path).map_err(problem)?;
    let device = digi_control::runtime_patch::device_short(&bytes)
        .ok_or("not a supported firmware image")?;
    let registry = device_profile::Registry::load().map_err(problem)?;
    let profile = registry
        .devices()
        .iter()
        .find(|p| p.short == device)
        .ok_or("unknown firmware device")?;
    if profile.card.is_none() {
        return Err("this firmware has no emulated card support".into());
    }
    Ok((
        Firmware::new(path, sha256_hex(&bytes), runtime, dsp),
        device.into(),
        bytes,
    ))
}

pub(super) trait WorkingCard {
    fn path(&self) -> Result<PathBuf, String>;
    fn read(&self, card: &Path) -> Result<CardCheckpoint, String>;
    /// `read`, giving up at the deadline.
    fn read_by(&self, card: &Path, _: &Deadline) -> Result<CardCheckpoint, String> {
        self.read(card)
    }
    /// Save the running pair beside the card (its overlay and token files), by the deadline. A checkpoint that ran late is stopped
    /// before this answers (as far as the deadline's grace allows). A runtime that is not a pair the controller can save declines.
    fn checkpoint(&self, _card: &Path, _: &Deadline) -> Result<ResumePoint, Declined> {
        Err(Declined::Unsupported)
    }
    /// The +Drive folder a card of `device` is built from when none is given (the controller's choice: the user's folder, the
    /// launcher's, else `plus_drive/<device>/`), when it holds something the card takes.
    fn device_folder(&self, _device: &str) -> Result<Option<PathBuf>, String> {
        Ok(None)
    }
}

pub(super) struct CardCheckpoint {
    bytes: Vec<u8>,
    image: String,
    base: String,
    dsp: bool,
}

impl CardCheckpoint {
    pub(super) fn new(bytes: Vec<u8>, image: String, base: String, dsp: bool) -> Self {
        Self {
            bytes,
            image,
            base,
            dsp,
        }
    }

    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub(super) fn image(&self) -> &str {
        &self.image
    }

    pub(super) fn base(&self) -> &str {
        &self.base
    }

    /// The image, whether the DSP runs, and the overlay bytes.
    pub(super) fn into_parts(self) -> (String, bool, Vec<u8>) {
        (self.image, self.dsp, self.bytes)
    }
}

/// The digest of the live card's state: what a checkpoint of it would be named (the checkpoint's own name is this digest).
pub(super) fn digest(working: &impl WorkingCard, card: &Path) -> Result<String, String> {
    Ok(sha256_hex(&working.read(card)?.bytes))
}

/// What the unsaved workspace's firmware file is now: its hash and device. The caller keeps them in the document (an edit that drops the image
/// pin, so the next checkpoint of the card matches the rebuilt firmware); nothing is written here.
#[derive(Serialize)]
pub(crate) struct Followed {
    sha256: String,
    device: String,
}

pub(super) fn refollow(root: &Path) -> Result<Followed, String> {
    let workspace = read(root)?;
    let old = workspace.document.emulator()?.firmware();
    let (firmware, device, _) = identify(old.path().to_path_buf(), old.runtime(), old.dsp())?;
    Ok(Followed {
        sha256: firmware.sha256().to_string(),
        device,
    })
}
