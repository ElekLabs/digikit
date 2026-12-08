//! Replace the card of an open emulator workspace: a card image or a folder of WAV files becomes the new base card, as a blob in the
//! working folder under its identity. The emulator section it answers is for the page, which puts its card into the document as an edit
//! (no checkpoint, no saved running state); the old card is not deleted, a later persist sweeps it.
use super::{
    add_emulator::add_card,
    bundle::{file_sha256, identify},
    document::{Emulator, Origin, problem},
    location::Location,
    sparse,
};
use digi_control::cards::build_card;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// What the new card is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Replacement {
    /// One card image file.
    Image,
    /// A +Drive folder: the builder makes the card from it.
    Folder,
}

impl Replacement {
    pub(super) fn parse(kind: &str) -> Result<Self, String> {
        match kind {
            "image" => Ok(Self::Image),
            "folder" => Ok(Self::Folder),
            _ => Err("unknown card source".into()),
        }
    }
}

/// Build the new card from `input` into `into` for the workspace's firmware, and answer its emulator section.
pub(super) fn replace_card(
    into: &Location,
    firmware: PathBuf,
    runtime: bool,
    dsp: bool,
    kind: Replacement,
    input: &Path,
) -> Result<Emulator, String> {
    let (pin, device, bytes) = identify(firmware, runtime, dsp)?;
    add_card(into, pin, Origin::Imported, |base| match kind {
        Replacement::Folder => {
            if !input.is_dir() {
                return Err("choose a +Drive folder".into());
            }
            build_card(&device, &bytes, input, base, |_, _| {}).map(|info| info.identity)
        }
        Replacement::Image => {
            let meta = fs::metadata(input).map_err(problem)?;
            if !meta.is_file() || meta.len() == 0 || meta.len() % 512 != 0 {
                return Err("card image must be a nonempty, 512-byte-aligned file".into());
            }
            sparse::copy(input, base).map_err(problem)?;
            file_sha256(base).map_err(problem)
        }
    })
}

#[cfg(test)]
mod tests;
