//! A new workspace: its firmware identified and its card built (from a +Drive folder or a card image), then written as a new location
//! by `persist`. What comes back is the location read, as an open gives it. A copy of an open workspace is Save As, not this.
use super::{
    blob::Blob,
    bundle::{OpenWorkspace, WorkingCard, file_sha256, identify},
    document::{Document, Origin, problem},
    persist::Staged,
    prepared::Prepared,
    source::Source,
    sparse,
    unsaved::card_for,
};
use digi_control::cards::build_card;
use serde::Deserialize;
use std::{fs, path::PathBuf};

/// Where the card of a new workspace comes from. The page asks only for `Built`; the slot may give a card the user chose.
#[derive(Default)]
enum CardSource {
    /// The device's +Drive folder, else an empty card.
    #[default]
    Built,
    /// A card image, or a +Drive folder.
    Imported(PathBuf),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Create {
    destination: PathBuf,
    name: String,
    firmware: PathBuf,
    #[serde(skip)]
    card: CardSource,
    runtime: bool,
    dsp: bool,
    /// Whether an open of the new workspace restores its checkpoint (the app's default for a new workspace).
    #[serde(default)]
    restore_checkpoint: Option<bool>,
    /// What the user chose is imported; the unsaved slot says when the app built the card.
    #[serde(skip)]
    origin: Origin,
    /// Files the new card is built with beyond its folder: the system package and the default modules (`prepared`). Only a card the app builds takes them.
    #[serde(default)]
    prepared: Prepared,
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
            card: CardSource::Imported(card),
            runtime,
            dsp,
            restore_checkpoint,
            prepared: Prepared::default(),
        }
    }
}

pub(super) fn named(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        "Untitled Workspace".into()
    } else {
        name.into()
    }
}

pub(super) fn create(working: &impl WorkingCard, input: Create) -> Result<OpenWorkspace, String> {
    let stage = Staged::begin(&input.destination)?;
    let (firmware, device, firmware_bytes) = identify(input.firmware, input.runtime, input.dsp)?;
    // a new card (`Built`) is what a new unsaved workspace gets: the device's +Drive folder, else an empty card
    let empty = tempfile::tempdir().map_err(problem)?;
    let (card, origin) = match &input.card {
        CardSource::Built => card_for(working, &device, None, empty.path()),
        CardSource::Imported(card) => (card.clone(), input.origin),
    };
    if !input.prepared.is_empty() && origin != Origin::Built {
        return Err("a card the user gave is their own: nothing is prepared on it".into());
    }
    let mut doc = Document::new(
        stage.id(),
        named(&input.name),
        device.clone(),
        firmware,
        origin,
    );
    // the card is built beside the new folder, so the base is linked into it, not copied again
    let build = tempfile::Builder::new()
        .prefix(".digikit-build-")
        .tempdir_in(
            stage
                .location()
                .root()
                .parent()
                .ok_or("pick a parent folder")?,
        )
        .map_err(problem)?;
    let base = build.path().join("base.img");
    let identity = if card.is_dir() {
        // the image's identity comes from the builder's ranges: the 4 GB file is never read back
        let prepared = (!input.prepared.is_empty())
            .then(|| input.prepared.stage(&card))
            .transpose()?;
        let folder = prepared
            .as_ref()
            .map_or(card.as_path(), |staged| staged.path());
        build_card(&device, &firmware_bytes, folder, &base, |_, _| {})?.identity
    } else {
        let meta = fs::metadata(&card).map_err(problem)?;
        if !meta.is_file() || meta.len() == 0 || meta.len() % 512 != 0 {
            return Err("card image must be a nonempty, 512-byte-aligned file".into());
        }
        sparse::copy(&card, &base).map_err(problem)?;
        file_sha256(&base).map_err(problem)?
    };
    if let Some(restore) = input.restore_checkpoint {
        doc.emulator_mut()?.set_restore_checkpoint(restore);
    }
    doc.emulator_mut()?.set_base_sha256(Some(identity.clone()));
    let sources = [Source::Held(Blob::Base(identity), base)];
    let root = stage.finish(&doc, &sources)?;
    drop(sources);
    drop(build);
    Ok(OpenWorkspace::new(
        root.canonicalize().map_err(problem)?,
        doc,
    ))
}

/// A workspace for a device on `port` and nothing else: a folder with the document, no card and no checkpoint. `root` is a new folder.
pub(super) fn create_hardware(
    root: &std::path::Path,
    name: &str,
    device: &str,
    port: &str,
) -> Result<OpenWorkspace, String> {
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
    let stage = Staged::begin(root)?;
    let doc = Document::new_hardware(stage.id(), named(name), device.into(), port.into());
    let root = stage.finish(&doc, &[])?;
    Ok(OpenWorkspace::new(
        root.canonicalize().map_err(problem)?,
        doc,
    ))
}

/// A workspace with no device and no target: a folder with just the document. `root` is a new folder.
pub(super) fn create_empty(root: &std::path::Path, name: &str) -> Result<OpenWorkspace, String> {
    let stage = Staged::begin(root)?;
    let doc = Document::new_empty(stage.id(), named(name));
    let root = stage.finish(&doc, &[])?;
    Ok(OpenWorkspace::new(
        root.canonicalize().map_err(problem)?,
        doc,
    ))
}

#[cfg(test)]
mod tests;
