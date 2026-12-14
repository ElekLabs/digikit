//! The unsaved slot: the workspace every run starts in. A new one is built beside the old one and swapped in, so a build that fails
//! leaves the old slot (and the app attached to it) as it was.
use super::{
    bundle::{OpenWorkspace, WorkingCard, identify, open_at},
    create::{Create, create, create_empty, create_hardware},
    document::{MANIFEST, Origin, problem},
    location::Location,
    prepared::Prepared,
};
use digi_control::cards::CardAdditions;
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Unsaved {
    firmware: PathBuf,
    card: Option<PathBuf>,
    runtime: bool,
    dsp: bool,
    #[serde(default)]
    restore_checkpoint: Option<bool>,
    /// The files the new card is prepared with (see `Create`); a card the user gave takes none.
    #[serde(default)]
    prepared: Prepared,
    #[serde(skip)]
    additions: CardAdditions,
}

impl Unsaved {
    /// Read the files of the plan from the host's store.
    pub(crate) fn prepare(
        &mut self,
        library: &Path,
        package: impl FnOnce() -> Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        self.additions = self.prepared.read(library, package)?;
        Ok(())
    }
}

/// The card of a new slot: a card the user gave (a command-line card) wins and is imported; else the device's folder as the controller
/// would choose it for a load (`default_card`); else an empty folder. Both of the last two are built here.
pub(super) fn card_for(
    working: &impl WorkingCard,
    device: &str,
    given: Option<PathBuf>,
    empty: &Path,
) -> (PathBuf, Origin) {
    if let Some(card) = given {
        return (card, Origin::Imported);
    }
    match working.device_folder(device) {
        Ok(Some(folder)) => (folder, Origin::Built),
        Ok(None) => (empty.to_path_buf(), Origin::Built),
        Err(error) => {
            log::warn!(target: "workspace", "no device folder for the new card: {error}");
            (empty.to_path_buf(), Origin::Built)
        }
    }
}

/// Build the new slot in a staging folder next to `slot`, then swap it in.
pub(super) fn create_unsaved(
    working: &impl WorkingCard,
    slot: &Path,
    input: Unsaved,
) -> Result<OpenWorkspace, String> {
    let staging = slot.with_file_name("unsaved.staging");
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(problem)?;
    }
    let (_, device, _) = identify(input.firmware.clone(), input.runtime, input.dsp)?;
    let empty = tempfile::tempdir().map_err(problem)?;
    let (card, origin) = card_for(working, &device, input.card, empty.path());
    let staged = create(
        working,
        Create::unsaved(
            staging.clone(),
            input.firmware,
            card,
            origin,
            input.runtime,
            input.dsp,
            input.restore_checkpoint,
        )
        .with_additions(input.additions),
    )
    .inspect_err(|_| {
        let _ = fs::remove_dir_all(&staging);
    })?;
    swap(&staged.root, slot)?;
    Ok(OpenWorkspace::new(slot.to_path_buf(), staged.document))
}

/// The slot of a hardware-only workspace: just the document. Built beside the old slot and swapped in like any other.
pub(super) fn create_unsaved_hardware(
    slot: &Path,
    device: &str,
    port: &str,
) -> Result<OpenWorkspace, String> {
    let staging = slot.with_file_name("unsaved.staging");
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(problem)?;
    }
    let staged = create_hardware(&staging, "", device, port).inspect_err(|_| {
        let _ = fs::remove_dir_all(&staging);
    })?;
    swap(&staged.root, slot)?;
    Ok(OpenWorkspace::new(slot.to_path_buf(), staged.document))
}

/// Open the slot: the workspace it holds, or, when there is none yet, a new empty one. Opening twice gives the same slot. A slot that holds
/// a document that cannot be read is an error, never replaced.
pub(super) fn open_slot(slot: &Path) -> Result<OpenWorkspace, String> {
    if slot.join(MANIFEST).exists() {
        return open_at(&Location::new(slot));
    }
    reset_slot(slot)
}

/// Replace the slot with a new empty workspace (no device, no target): built beside the old slot and swapped in like any other.
pub(super) fn reset_slot(slot: &Path) -> Result<OpenWorkspace, String> {
    let staging = slot.with_file_name("unsaved.staging");
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(problem)?;
    }
    let staged = create_empty(&staging, "").inspect_err(|_| {
        let _ = fs::remove_dir_all(&staging);
    })?;
    swap(&staged.root, slot)?;
    Ok(OpenWorkspace::new(slot.to_path_buf(), staged.document))
}

/// Put `staged` in the place of `slot`; the old slot comes back when that fails.
fn swap(staged: &Path, slot: &Path) -> Result<(), String> {
    let old = slot.with_file_name("unsaved.old");
    let _ = fs::remove_dir_all(&old);
    let had_slot = slot.exists();
    if had_slot {
        fs::rename(slot, &old).map_err(problem)?;
    }
    if let Err(error) = fs::rename(staged, slot) {
        if had_slot {
            let _ = fs::rename(&old, slot);
        }
        return Err(problem(error));
    }
    if had_slot {
        let _ = fs::remove_dir_all(&old);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
