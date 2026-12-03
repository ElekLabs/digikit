//! Portable bundle IO. No dialogs, window lifecycle or UI state.
use super::{
    document::{Attachment, BASE, Document, Firmware, Origin, TargetKind, asset, atomic, problem},
    resume::{Deadline, Declined, Patience, ResumePoint},
    sparse,
};
use digi_control::{
    cards::{PRIVATE_CARD_MARKER, RESUME_KEY, build_card},
    controller::overlay_path,
    firmware::sha256_hex,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

#[cfg(test)]
mod deadline_tests;
#[cfg(test)]
pub(in crate::workspace) mod tests;

#[derive(Serialize)]
pub(crate) struct OpenWorkspace {
    pub(super) root: PathBuf,
    pub(super) document: Document,
}

impl OpenWorkspace {
    pub(super) fn new(root: PathBuf, document: Document) -> Self {
        Self { root, document }
    }
}

pub(super) fn read(root: &Path) -> Result<OpenWorkspace, String> {
    let root = root.canonicalize().map_err(problem)?;
    let document = Document::open(&root)?;
    Ok(OpenWorkspace { root, document })
}

/// `read` for the open of a workspace: a document from before the base hash gets it now, hashing the base card once, and keeps it (a
/// folder that cannot be written is hashed again at the next open). Only an open hashes the base: a save at quit never does.
pub(super) fn open(root: &Path) -> Result<OpenWorkspace, String> {
    let mut workspace = read(root)?;
    let document = &mut workspace.document;
    if let Ok(emulator) = document.emulator_mut()
        && emulator.base_sha256().is_none()
        && let Ok(base) = asset(&workspace.root, BASE)
    {
        emulator.set_base_sha256(Some(file_sha256(&base).map_err(problem)?));
        let _ = document.publish(&workspace.root);
    }
    Ok(workspace)
}

/// SHA-256 of a file, read in blocks (a card image is large).
fn file_sha256(path: &Path) -> std::io::Result<String> {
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Create {
    destination: PathBuf,
    name: String,
    firmware: PathBuf,
    source: String,
    card: Option<PathBuf>,
    fork: Option<PathBuf>,
    runtime: bool,
    dsp: bool,
    /// Whether an open of the new workspace restores its checkpoint (the app's default for a new workspace; a fork keeps its original's).
    #[serde(default)]
    restore_checkpoint: Option<bool>,
    /// A fork's original as the page holds it, with edits not saved: it replaces the document the original's folder has.
    #[serde(default)]
    document: Option<Value>,
    /// What the user chose is imported; the unsaved slot says when the app built the card.
    #[serde(skip)]
    origin: Origin,
}

impl Create {
    /// The unsaved slot: a card image or +Drive folder (a folder of nothing for none).
    pub(super) fn unsaved(
        destination: PathBuf,
        firmware: PathBuf,
        card: PathBuf,
        origin: Origin,
        runtime: bool,
        dsp: bool,
        restore_checkpoint: Option<bool>,
    ) -> Self {
        Self {
            origin,
            destination,
            name: String::new(),
            firmware,
            source: if card.is_dir() { "folder" } else { "image" }.into(),
            card: Some(card),
            fork: None,
            runtime,
            dsp,
            restore_checkpoint,
            document: None,
        }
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

    fn pin(self, fw: &mut Firmware) -> Result<Vec<u8>, String> {
        if fw.sha256() != self.image && fw.sha256() != self.base {
            return Err("the running firmware does not match the workspace firmware".into());
        }
        if fw
            .image_sha256()
            .is_some_and(|expected| expected != self.image)
        {
            return Err("the running patch image has changed".into());
        }
        let runtime = self.image != fw.sha256();
        fw.pin(self.image, runtime, self.dsp);
        Ok(self.bytes)
    }
}

pub(super) fn write_overlay(root: &Path, doc: &mut Document, bytes: &[u8]) -> Result<(), String> {
    let sha = sha256_hex(bytes);
    let dir = root.join("card");
    if dir.canonicalize().map_err(problem)? != dir {
        return Err("workspace card folder must not be a symlink".into());
    }
    atomic(&dir, &format!("{sha}.overlay"), bytes)?;
    doc.emulator_mut()?.set_checkpoint(Some(sha));
    Ok(())
}

pub(super) fn create(working: &impl WorkingCard, input: Create) -> Result<OpenWorkspace, String> {
    let destination = input.destination;
    let parent = destination
        .parent()
        .ok_or("pick a parent folder")?
        .canonicalize()
        .map_err(problem)?;
    let leaf = destination
        .file_name()
        .ok_or("pick a new workspace folder name")?;
    let root = parent.join(leaf);
    if root.exists() {
        return Err("choose a new folder name; Save As does not overwrite workspaces".into());
    }
    let staging = tempfile::Builder::new()
        .prefix(".digikit-workspace-")
        .tempdir_in(&parent)
        .map_err(problem)?;
    let stage = staging.path();
    let base = stage.join(BASE);
    fs::create_dir(stage.join("card")).map_err(problem)?;
    let mut previous = input.fork.as_deref().map(read).transpose()?;
    if let (Some(previous), Some(held)) = (previous.as_mut(), input.document) {
        previous.document = Document::from_value(held)?;
    }
    if let Some(previous) = previous.as_ref().filter(|p| p.document.emulator().is_err()) {
        return fork_hardware(stage, &root, &input.name, previous);
    }
    let (firmware, device, firmware_bytes) = if let Some(previous) = &previous {
        (
            previous.document.emulator()?.firmware().clone(),
            previous.document.device().to_string(),
            Vec::new(),
        )
    } else {
        identify(input.firmware, input.runtime, input.dsp)?
    };
    let id = stage
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let name = input.name.trim();
    let mut doc = Document::new(
        id,
        if name.is_empty() {
            "Untitled Workspace".into()
        } else {
            name.into()
        },
        device,
        firmware,
        // a fork keeps the card of its original
        match &previous {
            Some(p) => p.document.emulator()?.origin(),
            None => input.origin,
        },
    );
    let mut overlay = None;
    if let Some(previous) = &previous {
        doc.set_dsp(previous.document.dsp().map(|dsp| dsp.selection()));
        sparse::copy(&asset(&previous.root, BASE)?, &base).map_err(problem)?;
        doc.emulator_mut()?
            .set_base_sha256(previous.document.base_sha256().map(str::to_string));
        overlay = if let Some(card) = &input.card {
            Some(
                working
                    .read(card)?
                    .pin(doc.emulator_mut()?.firmware_mut())?,
            )
        } else {
            previous
                .document
                .overlay(&previous.root)?
                .map(fs::read)
                .transpose()
                .map_err(problem)?
        };
    } else if input.source == "folder" {
        let dir = input
            .card
            .as_deref()
            .filter(|p| p.is_dir())
            .ok_or("choose a +Drive folder")?;
        // the image's identity comes from the builder's ranges: the 4 GB file is never read back
        let info = build_card(doc.device(), &firmware_bytes, dir, &base, |_, _| {})?;
        doc.emulator_mut()?.set_base_sha256(Some(info.identity));
    } else {
        let card = match input.source.as_str() {
            "live" => working.path()?,
            "image" => input.card.ok_or("choose a card image")?,
            _ => return Err("unknown card source".into()),
        };
        let meta = fs::metadata(&card).map_err(problem)?;
        if !meta.is_file() || meta.len() == 0 || meta.len() % 512 != 0 {
            return Err("card image must be a nonempty, 512-byte-aligned file".into());
        }
        sparse::copy(&card, &base).map_err(problem)?;
        if input.source == "live" {
            overlay = Some(
                working
                    .read(&card)?
                    .pin(doc.emulator_mut()?.firmware_mut())?,
            );
        }
    }
    if doc.base_sha256().is_none() {
        doc.emulator_mut()?
            .set_base_sha256(Some(file_sha256(&base).map_err(problem)?));
    }
    if previous.is_none()
        && let Some(restore) = input.restore_checkpoint
    {
        doc.emulator_mut()?.set_restore_checkpoint(restore);
    }
    if let Some(bytes) = overlay {
        write_overlay(stage, &mut doc, &bytes)?;
    }
    doc.publish(stage)?;
    fs::rename(stage, &root).map_err(problem)?;
    Ok(OpenWorkspace {
        root,
        document: doc,
    })
}

/// The fork of a workspace with no emulator section: the document (its hardware section, DSP selection and attachment list) under a new
/// id, and the files the attachments and the DSP reports name. There is no card to copy.
fn fork_hardware(
    stage: &Path,
    root: &Path,
    name: &str,
    previous: &OpenWorkspace,
) -> Result<OpenWorkspace, String> {
    for folder in ["attachments", "dsp"] {
        let from = previous.root.join(folder);
        if from.is_dir() {
            copy_folder(&from, &stage.join(folder))?;
        }
    }
    let _ = fs::remove_dir(stage.join("card"));
    let id = stage
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let name = name.trim();
    let doc = previous.document.forked(
        id,
        if name.is_empty() {
            previous.document.name().to_string()
        } else {
            name.into()
        },
    );
    doc.publish(stage)?;
    fs::rename(stage, root).map_err(problem)?;
    Ok(OpenWorkspace {
        root: root.to_path_buf(),
        document: doc,
    })
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(problem)?;
    for entry in fs::read_dir(from).map_err(problem)? {
        let entry = entry.map_err(problem)?;
        let target = to.join(entry.file_name());
        // a link is not followed: only the workspace's own files are copied
        let kind = entry.file_type().map_err(problem)?;
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target).map_err(problem)?;
        }
    }
    Ok(())
}

/// A workspace for a device on `port` and nothing else: a folder with the document, no card and no checkpoint. `root` is a new folder.
pub(super) fn create_hardware(
    root: &Path,
    name: &str,
    device: &str,
    port: &str,
) -> Result<OpenWorkspace, String> {
    let parent = root
        .parent()
        .ok_or("pick a parent folder")?
        .canonicalize()
        .map_err(problem)?;
    let leaf = root.file_name().ok_or("pick a new workspace folder name")?;
    let root = parent.join(leaf);
    if root.exists() {
        return Err("choose a new folder name; Save As does not overwrite workspaces".into());
    }
    let known = device_profile::Registry::load()
        .map_err(problem)?
        .devices()
        .iter()
        .any(|p| p.short == device);
    if !known {
        return Err("unknown device".into());
    }
    if port.trim().is_empty() {
        return Err("choose the port of the device".into());
    }
    let staging = tempfile::Builder::new()
        .prefix(".digikit-workspace-")
        .tempdir_in(&parent)
        .map_err(problem)?;
    let stage = staging.path();
    let id = stage
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let name = name.trim();
    let doc = Document::new_hardware(
        id,
        if name.is_empty() {
            "Untitled Workspace".into()
        } else {
            name.into()
        },
        device.into(),
        port.into(),
    );
    doc.publish(stage)?;
    fs::rename(stage, &root).map_err(problem)?;
    Ok(OpenWorkspace {
        root,
        document: doc,
    })
}

#[cfg(test)]
pub(super) fn save(
    working: &impl WorkingCard,
    root: &Path,
    card: Option<&Path>,
    name: &str,
) -> Result<OpenWorkspace, String> {
    save_resumable(working, root, card, name, None)
}

/// `save`, and with `resume` (how long the whole save may take) the running pair is saved too, so the next open resumes it. A pair the
/// controller cannot save, or does not save in time, leaves the save as it is without one: the overlay read first is always saved.
/// This saves the document the folder has (the quit of the unsaved slot): `name` replaces its name unless it is empty.
pub(super) fn save_resumable(
    working: &impl WorkingCard,
    root: &Path,
    card: Option<&Path>,
    name: &str,
    resume: Option<Patience>,
) -> Result<OpenWorkspace, String> {
    let mut workspace = read(root)?;
    if !name.trim().is_empty() {
        workspace.document.set_name(name.trim().into());
    }
    save_into(working, workspace, card, resume)
}

/// Save `document` as the workspace in `root`: the card's overlay (and with `resume` the running state) first, then the document, atomically,
/// so a crash leaves either the old document with the old card or the new one with the new card. The folder's own document must be this
/// workspace's (the same id), or none (a recovery folder). The caller has parsed the document (`Document::from_value`).
pub(super) fn save_document(
    working: &impl WorkingCard,
    root: &Path,
    document: Document,
    card: Option<&Path>,
    resume: Option<Patience>,
) -> Result<OpenWorkspace, String> {
    let root = root.canonicalize().map_err(problem)?;
    if let Ok(on_disk) = Document::open(&root)
        && on_disk.id() != document.id()
    {
        return Err("this folder holds another workspace".into());
    }
    save_into(working, OpenWorkspace { root, document }, card, resume)
}

fn save_into(
    working: &impl WorkingCard,
    mut workspace: OpenWorkspace,
    card: Option<&Path>,
    resume: Option<Patience>,
) -> Result<OpenWorkspace, String> {
    let deadline = resume.map(Deadline::start);
    let doc = &mut workspace.document;
    if let Some(card) = card {
        let read = match &deadline {
            Some(deadline) => working.read_by(card, deadline)?,
            None => working.read(card)?,
        };
        let bytes = read.pin(doc.emulator_mut()?.firmware_mut())?;
        let point = deadline.as_ref().and_then(|deadline| match working.checkpoint(card, deadline) {
            Ok(point) => Some(point),
            Err(Declined::Unsupported) => None,
            Err(Declined::Failed(why)) => {
                eprintln!(
                    "workspace: no checkpoint of the running state, saving the card alone: {why}"
                );
                None
            }
            Err(Declined::TimedOut) => {
                eprintln!(
                    "workspace: the checkpoint of the running state ran late, saving the card alone"
                );
                // The late job may have written the card's token and overlay: the live card no longer names a checkpoint, as the
                // document does not
                let _ = fs::remove_file(card.with_file_name(RESUME_KEY));
                None
            }
        });
        match point {
            // The card as the checkpoint left it: the overlay file it wrote is the one the key hashes, so it is the one saved. With
            // no file the card has no writes at all (a card with none has the "-" identity, not that of an empty file).
            Some(point) => {
                match fs::read(overlay_path(card)) {
                    Ok(saved) => write_overlay(&workspace.root, doc, &saved)?,
                    Err(_) => doc.emulator_mut()?.set_checkpoint(None),
                }
                doc.emulator_mut()?.keep_resume(point);
            }
            None => write_overlay(&workspace.root, doc, &bytes)?,
        }
    }
    doc.publish(&workspace.root)?;
    Ok(workspace)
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

pub(super) fn mount(workspace: &OpenWorkspace) -> Result<(TempDir, PathBuf), String> {
    let base = asset(&workspace.root, BASE)?;
    let emulator = workspace.document.emulator()?;
    let overlay = workspace.document.overlay(&workspace.root)?;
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
    let base_sha = emulator
        .base_sha256()
        .ok_or("the workspace has no base card hash")?;
    let key = format!("workbench:{}:{base_sha}", workspace.document.id());
    fs::write(dir.path().join("card.key"), key).map_err(problem)?;
    // a checkpoint of the running pair is the card of a used session, and its token names the state the controller resumes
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
    if let Some(resume) = resume {
        fs::write(dir.path().join(RESUME_KEY), resume.token()).map_err(problem)?;
    }
    if let Some(src) = overlay {
        fs::copy(src, dir.path().join("overlay.bin")).map_err(problem)?;
    }
    Ok((dir, image))
}

/// Copy a capture, WAV or audio report into the workspace folder and return its list entry. The document is the caller's: the entry goes into
/// it as an edit and reaches the folder at the next save. A file copied and not saved stays in the folder, unused.
pub(super) fn attach(
    root: PathBuf,
    source: PathBuf,
    target: Option<TargetKind>,
) -> Result<Attachment, String> {
    let root = root.canonicalize().map_err(problem)?;
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid file name")?
        .to_string();
    let bytes = fs::read(&source).map_err(problem)?;
    let (kind, ext) = if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        ("audio", "wav")
    } else {
        let value: Value = serde_json::from_slice(&bytes).map_err(problem)?;
        match value["schema"].as_str() {
            Some("dk.profile/1" | "dk.calcaptures/1") => ("capture", "capture.json"),
            Some("dk.audio-render/1" | "dk.audio-compare/1") => ("comparison", "json"),
            _ => return Err("not a supported capture, WAV or audio report".into()),
        }
    };
    let leaf = format!("{}.{ext}", sha256_hex(&bytes));
    let dir = root.join("attachments");
    fs::create_dir_all(&dir).map_err(problem)?;
    if dir.canonicalize().map_err(problem)? != dir {
        return Err("workspace attachments folder must not be a symlink".into());
    }
    atomic(&dir, &leaf, &bytes)?;
    Ok(Attachment::new(
        name,
        kind.into(),
        format!("attachments/{leaf}"),
        target,
    ))
}
