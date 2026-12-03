//! Set up the emulator in a workspace that has none (a hardware workspace): the firmware is identified, a card is built beside the
//! document and the emulator section is added. The workspace keeps its target; the user switches to the emulator afterwards.
use super::{
    bundle::{OpenWorkspace, WorkingCard, identify, read},
    document::{BASE, Firmware, Origin, problem},
    unsaved::card_for,
};
use digi_control::cards::build_card;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Add the emulator section to the workspace in `root`. The firmware must be for the workspace's device model. The card is built from the
/// device's +Drive folder, else empty, as for a new unsaved workspace. A failure leaves the folder as it was.
pub(super) fn add_emulator(
    working: &impl WorkingCard,
    root: &Path,
    firmware: PathBuf,
    runtime: bool,
    dsp: bool,
) -> Result<OpenWorkspace, String> {
    let mut workspace = read(root)?;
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
fn add_card(
    mut workspace: OpenWorkspace,
    pin: Firmware,
    origin: Origin,
    build: impl FnOnce(&Path) -> Result<String, String>,
) -> Result<OpenWorkspace, String> {
    let card_dir = workspace.root.join("card");
    fs::create_dir(&card_dir).map_err(|_| "the workspace folder has a card folder already")?;
    let built = (|| {
        let identity = build(&workspace.root.join(BASE))?;
        workspace
            .document
            .add_emulator(pin, origin)?
            .set_base_sha256(Some(identity));
        workspace.document.publish(&workspace.root)
    })();
    if let Err(error) = built {
        let _ = fs::remove_dir_all(&card_dir);
        return Err(error);
    }
    Ok(workspace)
}

#[cfg(test)]
mod tests;
