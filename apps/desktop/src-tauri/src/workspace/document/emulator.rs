use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Firmware {
    path: PathBuf,
    sha256: String,
    runtime: bool,
    dsp: bool,
    image_sha256: Option<String>,
}

impl Firmware {
    pub(crate) fn new(path: PathBuf, sha256: String, runtime: bool, dsp: bool) -> Self {
        Self {
            path,
            sha256,
            runtime,
            dsp,
            image_sha256: None,
        }
    }

    pub(super) fn with_pin(mut self, image_sha256: Option<String>) -> Self {
        self.image_sha256 = image_sha256;
        self
    }

    pub(crate) fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub(crate) fn sha256(&self) -> &str {
        &self.sha256
    }

    pub(crate) fn runtime(&self) -> bool {
        self.runtime
    }

    pub(crate) fn dsp(&self) -> bool {
        self.dsp
    }

    pub(crate) fn image_sha256(&self) -> Option<&str> {
        self.image_sha256.as_deref()
    }

    /// The runtime choice changes: the image pin belongs to the old choice.
    pub(crate) fn set_runtime(&mut self, runtime: bool) {
        self.runtime = runtime;
        self.image_sha256 = None;
    }

    /// The DSP choice changes: the image pin belongs to the old choice.
    pub(crate) fn set_dsp(&mut self, dsp: bool) {
        self.dsp = dsp;
        self.image_sha256 = None;
    }

    /// The running pair's image: its pin, and the choices it was built with.
    pub(crate) fn pin(&mut self, image: String, runtime: bool, dsp: bool) {
        self.runtime = runtime;
        self.image_sha256 = Some(image);
        self.dsp = dsp;
    }

    /// The firmware file is another build now (or in another place): the pin goes.
    pub(crate) fn follow(&mut self, sha256: String) {
        self.sha256 = sha256;
        self.image_sha256 = None;
    }

    pub(crate) fn set_path(&mut self, path: PathBuf) {
        self.path = path;
    }

    #[cfg(test)]
    pub(crate) fn set_image_sha256(&mut self, sha: Option<String>) {
        self.image_sha256 = sha;
    }
}

/// Where the card came from: built by the app (an empty card, or the device's folder) or imported by the user (an image, a folder, a
/// command-line card, a live card). Only a built card that has no checkpoint yet is fresh: the default modules go on it once.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Origin {
    Built,
    /// A document from before the field has a card nobody built here.
    #[default]
    Imported,
}

/// The card of the emulator: where it came from, its base image and the checkpoint saved over it.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Card {
    pub(super) origin: Origin,
    /// SHA-256 of `card/base.img`, written once with it: the card's content identity (the mount key) never rehashes the image.
    /// A document from before the field gets it when it is opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) base_sha256: Option<String>,
    pub(super) checkpoint: Option<String>,
}

/// The running state a checkpoint saved with the card (`checkpoint` RPC of the controller): the next open of the same card restores it
/// instead of booting. It belongs to the card overlay named by `overlay` (a later overlay-only save leaves it behind, unused), to the
/// MAIN and the SHARC core it was made on, and carries the time it was saved for the Log.
#[derive(Clone, Deserialize, Serialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Resume {
    overlay: Option<String>,
    token: String,
    main: String,
    core: String,
    saved_ms: u64,
}

impl Resume {
    pub(crate) fn new(
        overlay: Option<String>,
        token: String,
        main: String,
        core: String,
        saved_ms: u64,
    ) -> Self {
        Self {
            overlay,
            token,
            main,
            core,
            saved_ms,
        }
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }
}

fn yes() -> bool {
    true
}

/// The emulator section: the firmware, the card and the saved running state. A hardware-only workspace has none.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Emulator {
    firmware: Firmware,
    /// Whether an open restores the saved checkpoint instead of booting.
    #[serde(default = "yes")]
    restore_checkpoint: bool,
    card: Card,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resume: Option<Resume>,
}

impl Emulator {
    pub(super) fn new(firmware: Firmware, origin: Origin) -> Self {
        Self {
            firmware,
            restore_checkpoint: true,
            card: Card {
                origin,
                base_sha256: None,
                checkpoint: None,
            },
            resume: None,
        }
    }

    /// A section as the older formats kept it, in the fields of the document.
    pub(super) fn from_parts(
        firmware: Firmware,
        origin: Origin,
        base_sha256: Option<String>,
        checkpoint: Option<String>,
        resume: Option<Resume>,
    ) -> Self {
        Self {
            firmware,
            restore_checkpoint: true,
            card: Card {
                origin,
                base_sha256,
                checkpoint,
            },
            resume,
        }
    }

    pub(crate) fn firmware(&self) -> &Firmware {
        &self.firmware
    }

    pub(crate) fn firmware_mut(&mut self) -> &mut Firmware {
        &mut self.firmware
    }

    #[cfg(test)]
    pub(crate) fn restore_checkpoint(&self) -> bool {
        self.restore_checkpoint
    }

    pub(super) fn set_restore_checkpoint(&mut self, restore: bool) {
        self.restore_checkpoint = restore;
    }

    pub(crate) fn origin(&self) -> Origin {
        self.card.origin
    }

    pub(crate) fn base_sha256(&self) -> Option<&str> {
        self.card.base_sha256.as_deref()
    }

    pub(crate) fn set_base_sha256(&mut self, sha: Option<String>) {
        self.card.base_sha256 = sha;
    }

    pub(crate) fn checkpoint(&self) -> Option<&str> {
        self.card.checkpoint.as_deref()
    }

    pub(crate) fn set_checkpoint(&mut self, sha: Option<String>) {
        self.card.checkpoint = sha;
    }

    #[cfg(test)]
    pub(crate) fn resume(&self) -> Option<&Resume> {
        self.resume.as_ref()
    }

    pub(crate) fn set_resume(&mut self, resume: Option<Resume>) {
        self.resume = resume;
    }

    /// The saved running state, while the card is still the overlay it was saved with. A later overlay-only save moves the card on.
    pub(crate) fn live_resume(&self) -> Option<&Resume> {
        self.resume
            .as_ref()
            .filter(|resume| resume.overlay.as_deref() == self.card.checkpoint.as_deref())
    }

    /// The overlay the checkpoint was saved with belongs to the card as it is now (a new `Resume` names it).
    pub(crate) fn overlay_name(&self) -> Option<String> {
        self.card.checkpoint.clone()
    }

    pub(super) fn valid(&self) -> bool {
        hash(&self.firmware.sha256)
            && self.firmware.image_sha256.as_deref().is_none_or(hash)
            && self.card.checkpoint.as_deref().is_none_or(hash)
            && self.card.base_sha256.as_deref().is_none_or(hash)
    }
}

fn hash(v: &str) -> bool {
    v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())
}
