//! A new workspace: its firmware identified and its card built (from a +Drive folder, a card image or the live card), then written as a new
//! location by `persist`. What comes back is the location read, as an open gives it.
use super::{
    blob::Blob,
    bundle::{OpenWorkspace, WorkingCard, file_sha256, identify},
    capture::{Mode, capture},
    document::{Document, Origin, problem},
    persist::Staged,
    source::Source,
    sparse,
};
use digi_control::cards::build_card;
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Create {
    destination: PathBuf,
    name: String,
    firmware: PathBuf,
    source: String,
    card: Option<PathBuf>,
    runtime: bool,
    dsp: bool,
    /// Whether an open of the new workspace restores its checkpoint (the app's default for a new workspace).
    #[serde(default)]
    restore_checkpoint: Option<bool>,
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
            runtime,
            dsp,
            restore_checkpoint,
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
    let mut doc = Document::new(
        stage.id(),
        named(&input.name),
        device,
        firmware,
        input.origin,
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
    let mut live = None;
    let identity = if input.source == "folder" {
        let dir = input
            .card
            .as_deref()
            .filter(|p| p.is_dir())
            .ok_or("choose a +Drive folder")?;
        // the image's identity comes from the builder's ranges: the 4 GB file is never read back
        build_card(doc.device(), &firmware_bytes, dir, &base, |_, _| {})?.identity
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
            live = capture(
                working,
                &card,
                Mode::Overlay,
                doc.emulator()?.firmware(),
                None,
            )?;
        }
        file_sha256(&base).map_err(problem)?
    };
    if let Some(restore) = input.restore_checkpoint {
        doc.emulator_mut()?.set_restore_checkpoint(restore);
    }
    doc.emulator_mut()?.set_base_sha256(Some(identity.clone()));
    if let Some(live) = &live {
        live.apply(&mut doc)?;
    }
    let held = Source::Held(Blob::Base(identity), base);
    let mut sources = vec![held];
    sources.extend(live.as_ref().map(Source::Capture));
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

#[cfg(test)]
mod tests;
