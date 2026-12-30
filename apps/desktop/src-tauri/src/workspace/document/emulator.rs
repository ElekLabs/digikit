use super::machine::Machine;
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
}

/// Where the card came from: built by the app (an empty card, or the device's folder) or imported by the user (an image, a folder, a
/// command-line card, a live card). Only a built card that is not set up yet gets the default modules, once.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Origin {
    Built,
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
    /// The card was set up once (its default modules went on): written by the page after an install, or by `create` for a card it prepared; absent on an older document (not set up).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) set_up: bool,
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

    /// The card overlay this running state belongs to.
    pub(super) fn overlay(&self) -> Option<&str> {
        self.overlay.as_deref()
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    pub(crate) fn main(&self) -> &str {
        &self.main
    }

    pub(crate) fn core(&self) -> &str {
        &self.core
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
    pub(in crate::workspace) fn new(firmware: Firmware, origin: Origin) -> Self {
        Self {
            firmware,
            restore_checkpoint: true,
            card: Card {
                origin,
                base_sha256: None,
                checkpoint: None,
                set_up: false,
            },
            resume: None,
        }
    }

    pub(crate) fn firmware(&self) -> &Firmware {
        &self.firmware
    }

    pub(crate) fn restore_checkpoint(&self) -> bool {
        self.restore_checkpoint
    }

    pub(crate) fn set_restore_checkpoint(&mut self, restore: bool) {
        self.restore_checkpoint = restore;
    }

    pub(crate) fn base_sha256(&self) -> Option<&str> {
        self.card.base_sha256.as_deref()
    }

    pub(crate) fn set_base_sha256(&mut self, sha: Option<String>) {
        self.card.base_sha256 = sha;
    }

    /// The card holds the files its setup installs: `create` prepared them before the first boot.
    pub(crate) fn mark_set_up(&mut self) {
        self.card.set_up = true;
    }

    pub(crate) fn checkpoint(&self) -> Option<&str> {
        self.card.checkpoint.as_deref()
    }

    pub(crate) fn resume(&self) -> Option<&Resume> {
        self.resume.as_ref()
    }

    /// Forget the saved running state (its pair is not to be found: the next start is cold). Never makes the pair inconsistent.
    pub(crate) fn drop_resume(&mut self) {
        self.resume = None;
    }

    /// The fields the machine owns (see `machine.rs`).
    pub(crate) fn machine(&self) -> Machine {
        Machine::new(
            self.card.checkpoint.clone(),
            self.resume.clone(),
            self.firmware.image_sha256.clone(),
        )
    }

    /// Take the machine fields; nothing else of the section changes.
    pub(crate) fn set_machine(&mut self, machine: Machine) {
        let (checkpoint, resume, image_sha256) = machine.into_parts();
        self.card.checkpoint = checkpoint;
        self.resume = resume;
        self.firmware.image_sha256 = image_sha256;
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
