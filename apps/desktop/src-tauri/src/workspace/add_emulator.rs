//! Set up the emulator in a workspace that has none (a hardware workspace): the firmware is identified and a card is built beside the
//! document. The emulator section comes back to the caller, who adds it to its document as an edit; the folder has the card, not the
//! section, until the next save. A card built and not saved is an orphan: the next set-up replaces it.
use super::{
    bundle::{OpenWorkspace, WorkingCard, identify, read},
    document::{BASE, Emulator, Firmware, Origin, problem},
    unsaved::card_for,
};
use digi_control::cards::build_card;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Build the card of the emulator for the workspace in `root` and return its emulator section. The firmware must be for the workspace's
/// device model. The card is built from the device's +Drive folder, else empty, as for a new unsaved workspace. A failure leaves the folder
/// as it was.
pub(super) fn add_emulator(
    working: &impl WorkingCard,
    root: &Path,
    firmware: PathBuf,
    runtime: bool,
    dsp: bool,
) -> Result<Emulator, String> {
    let workspace = read(root)?;
    if workspace.document.emulator().is_ok() {
        return Err("this workspace has an emulator already".into());
    }
    let (pin, device, bytes) = identify(firmware, runtime, dsp)?;
    if device != workspace.document.device() {
        return Err(format!(
            "this firmware is for {device}, but the workspace is for {}",
            workspace.document.device()
        ));
    }
    let empty = tempfile::tempdir().map_err(problem)?;
    let (source, origin) = card_for(working, &device, None, empty.path());
    add_card(workspace, pin, origin, |base| {
        build_card(&device, &bytes, &source, base, |_, _| {}).map(|info| info.identity)
    })
}

/// Give `workspace` the emulator section for `pin` and the card `build` writes to the base image path (it returns the card's identity).
/// The section is returned; the folder's document is not written. A card folder the document does not know is an orphan and goes.
fn add_card(
    mut workspace: OpenWorkspace,
    pin: Firmware,
    origin: Origin,
    build: impl FnOnce(&Path) -> Result<String, String>,
) -> Result<Emulator, String> {
    let card_dir = workspace.root.join("card");
    if card_dir.exists() {
        fs::remove_dir_all(&card_dir).map_err(problem)?;
    }
    fs::create_dir(&card_dir).map_err(problem)?;
    let built = (|| {
        let identity = build(&workspace.root.join(BASE))?;
        let emulator = workspace.document.add_emulator(pin, origin)?;
        emulator.set_base_sha256(Some(identity));
        Ok(emulator.clone())
    })();
    if built.is_err() {
        let _ = fs::remove_dir_all(&card_dir);
    }
    built
}

#[cfg(test)]
mod tests;
