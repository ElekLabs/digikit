//! The formats before `dk.workspace/3` (`dk.session/1`, `dk.session/2`, `dk.workspace/2` and the legacy `session.json`): they are read and
//! migrated, never written. They kept the emulator's fields at the top and had one target, the emulator or a device on a port.
use super::{
    Attachment, Document,
    emulator::{Emulator, Firmware, Origin, Resume},
    hardware::Hardware,
    target::TargetKind,
};
use crate::workspace::dsp::Dsp;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OldFirmware {
    path: PathBuf,
    sha256: String,
    device: String,
    runtime: bool,
    dsp: bool,
    image_sha256: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum OldTarget {
    #[default]
    Emulator,
    Device {
        #[allow(dead_code)]
        device: String,
        port: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Old {
    id: String,
    name: String,
    firmware: OldFirmware,
    #[serde(default)]
    target: OldTarget,
    #[serde(default)]
    origin: Origin,
    checkpoint: Option<String>,
    #[serde(default)]
    base_sha256: Option<String>,
    #[serde(default)]
    resume: Option<Resume>,
    #[serde(default)]
    attachments: Vec<Attachment>,
    #[serde(default)]
    dsp: Option<Dsp>,
}

impl Old {
    /// The document as version 3 has it. A version 1 document has no target: it is the emulator.
    pub(super) fn migrate(self, v1: bool) -> Document {
        let old = self.firmware;
        let emulator = Emulator::from_parts(
            Firmware::new(old.path, old.sha256, old.runtime, old.dsp).with_pin(old.image_sha256),
            self.origin,
            self.base_sha256,
            self.checkpoint,
            self.resume,
        );
        let (target, hardware) = match self.target {
            OldTarget::Device { port, .. } if !v1 => {
                (TargetKind::Hardware, Some(Hardware::new(port)))
            }
            _ => (TargetKind::Emulator, None),
        };
        Document::assemble(
            self.id,
            self.name,
            old.device,
            target,
            Some(emulator),
            hardware,
            self.dsp,
            self.attachments,
        )
    }
}
