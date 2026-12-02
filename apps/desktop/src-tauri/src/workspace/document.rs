use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;

use super::dsp::Dsp;

const SCHEMA: &str = "dk.workspace/2";
/// The names of the format before the rename (the first was written with no target, the second with one). They are read, never written.
const LEGACY_SCHEMA_V1: &str = "dk.session/1";
const LEGACY_SCHEMA_V2: &str = "dk.session/2";
pub(super) const MANIFEST: &str = "workspace.json";
/// The manifest of a folder written before the rename; it moves to `MANIFEST` at the next save.
pub(super) const LEGACY_MANIFEST: &str = "session.json";
pub(super) const BASE: &str = "card/base.img";

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Firmware {
    pub(super) path: PathBuf,
    pub(super) sha256: String,
    pub(super) device: String,
    pub(super) runtime: bool,
    pub(super) dsp: bool,
    pub(super) image_sha256: Option<String>,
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

/// What the workspace talks to: the emulator, or a device on a MIDI port.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Target {
    #[default]
    Emulator,
    Device {
        device: String,
        port: String,
    },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Attachment {
    pub(super) path: String,
    pub(super) kind: String,
    pub(super) name: String,
}

/// The running state a checkpoint saved with the card (`checkpoint` RPC of the controller): the next open of the same card restores it
/// instead of booting. It belongs to the card overlay named by `overlay` (a later overlay-only save leaves it behind, unused), to the
/// MAIN and the SHARC core it was made on, and carries the time it was saved for the Log.
#[derive(Clone, Deserialize, Serialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub(super) struct Resume {
    pub(super) overlay: Option<String>,
    pub(super) token: String,
    pub(super) main: String,
    pub(super) core: String,
    pub(super) saved_ms: u64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Document {
    schema: String,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) firmware: Firmware,
    #[serde(default)]
    pub(super) target: Target,
    #[serde(default)]
    pub(super) origin: Origin,
    pub(super) checkpoint: Option<String>,
    /// SHA-256 of `card/base.img`, written once with it: the card's content identity (the mount key) never rehashes the image.
    /// A document from before the field gets it when it is opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) base_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) resume: Option<Resume>,
    #[serde(default)]
    pub(super) attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) dsp: Option<Dsp>,
}

impl Document {
    pub(super) fn new(id: String, name: String, firmware: Firmware, origin: Origin) -> Self {
        Self {
            schema: SCHEMA.into(),
            id,
            name,
            firmware,
            target: Target::Emulator,
            origin,
            checkpoint: None,
            base_sha256: None,
            resume: None,
            attachments: Vec::new(),
            dsp: None,
        }
    }

    pub(super) fn open(root: &Path) -> Result<Self, String> {
        let file = asset(root, MANIFEST).or_else(|_| asset(root, LEGACY_MANIFEST))?;
        Self::parse(&fs::read(&file).map_err(problem)?)
    }

    /// Read a document; the legacy names and version 1 migrate on the way in.
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let mut doc: Self = serde_json::from_slice(bytes).map_err(problem)?;
        // A version 1 document has no target: it is the emulator. It is written as `dk.workspace/2` from the next save.
        if doc.schema == LEGACY_SCHEMA_V1 {
            doc.schema = SCHEMA.into();
            doc.target = Target::Emulator;
        } else if doc.schema == LEGACY_SCHEMA_V2 {
            doc.schema = SCHEMA.into();
        }
        if doc.schema != SCHEMA
            || doc.id.is_empty()
            || !hash(&doc.firmware.sha256)
            || doc
                .firmware
                .image_sha256
                .as_deref()
                .is_some_and(|v| !hash(v))
            || doc.checkpoint.as_deref().is_some_and(|v| !hash(v))
            || doc.base_sha256.as_deref().is_some_and(|v| !hash(v))
            || doc.dsp.as_ref().is_some_and(|v| !v.valid())
        {
            return Err("not a supported Workbench workspace".into());
        }
        Ok(doc)
    }

    pub(super) fn publish(&self, root: &Path) -> Result<(), String> {
        let mut bytes = serde_json::to_vec_pretty(self).map_err(problem)?;
        bytes.push(b'\n');
        atomic(root, MANIFEST, &bytes)?;
        // one manifest only: the legacy one is superseded
        let _ = fs::remove_file(root.join(LEGACY_MANIFEST));
        Ok(())
    }

    pub(super) fn overlay(&self, root: &Path) -> Result<Option<PathBuf>, String> {
        self.checkpoint
            .as_ref()
            .map(|sha| {
                let file = asset(root, &format!("card/{sha}.overlay"))?;
                let bytes = fs::read(&file).map_err(problem)?;
                if digi_control::firmware::sha256_hex(&bytes) != *sha {
                    return Err("saved card checkpoint failed its checksum".into());
                }
                Ok(file)
            })
            .transpose()
    }
}

fn hash(v: &str) -> bool {
    v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn asset(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let rel = Path::new(relative);
    if rel.as_os_str().is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err("invalid workspace asset path".into());
    }
    let path = root.join(rel).canonicalize().map_err(problem)?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(format!(
            "workspace asset is not a file inside the workspace: {relative}"
        ));
    }
    Ok(path)
}

pub(super) fn atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = NamedTempFile::new_in(dir).map_err(problem)?;
    tmp.write_all(bytes).map_err(problem)?;
    tmp.as_file().sync_all().map_err(problem)?;
    tmp.persist(dir.join(name)).map_err(problem)?;
    #[cfg(unix)]
    fs::File::open(dir)
        .and_then(|f| f.sync_all())
        .map_err(problem)?;
    Ok(())
}

pub(super) fn problem(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests;
