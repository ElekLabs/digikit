//! Set up the emulator in a workspace that has none (a hardware workspace): the firmware is identified and a card is built as a blob in
//! the working folder (the slot for an unsaved one), under its identity. The emulator section comes back to the caller, who adds it to
//! its document as an edit; the saved folder has the card only after the next Save. Nothing is deleted: a card built and not saved is
//! swept by a later persist that does not name it.
use super::{
    blob::Blob,
    bundle::{WorkingCard, identify},
    document::{Emulator, Firmware, Origin, problem},
    location::Location,
    unsaved::card_for,
};
use digi_control::cards::build_card;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Build the card of the emulator for the workspace saved in `saved` into `into` and return its emulator section. The firmware must be
/// for the workspace's device model. The card is built from the device's +Drive folder, else empty, as for a new unsaved workspace.
pub(super) fn add_emulator(
    working: &impl WorkingCard,
    saved: &Location,
    into: &Location,
    firmware: PathBuf,
    runtime: bool,
    dsp: bool,
) -> Result<Emulator, String> {
    let document = saved.read_document()?;
    if document.emulator().is_ok() {
        return Err("this workspace has an emulator already".into());
    }
    let (pin, device, bytes) = identify(firmware, runtime, dsp)?;
    if device != document.device() {
        return Err(format!(
            "this firmware is for {device}, but the workspace is for {}",
            document.device()
        ));
    }
    let empty = tempfile::tempdir().map_err(problem)?;
    let (source, origin) = card_for(working, &device, None, empty.path());
    add_card(into, pin, origin, |base| {
        build_card(&device, &bytes, &source, base, |_, _| {}).map(|info| info.identity)
    })
}

/// The emulator section for `pin`, with the card `build` writes to the path it is given (it returns the card's identity) put into `into`
/// under that identity. A card of that identity that is there already stays.
fn add_card(
    into: &Location,
    pin: Firmware,
    origin: Origin,
    build: impl FnOnce(&Path) -> Result<String, String>,
) -> Result<Emulator, String> {
    let dir = into.root().join("card").join("base");
    fs::create_dir_all(&dir).map_err(problem)?;
    let tmp = tempfile::Builder::new()
        .prefix(".tmp")
        .tempdir_in(&dir)
        .map_err(problem)?;
    let built = tmp.path().join("base.img");
    let identity = build(&built)?;
    let part = Blob::Base(identity.clone()).parts().remove(0);
    let place = into.root().join(part);
    if !place.exists() {
        fs::File::open(&built)
            .and_then(|f| f.sync_all())
            .map_err(problem)?;
        fs::rename(&built, &place).map_err(problem)?;
    }
    let mut emulator = Emulator::new(pin, origin);
    emulator.set_base_sha256(Some(identity));
    Ok(emulator)
}

#[cfg(test)]
mod tests;
