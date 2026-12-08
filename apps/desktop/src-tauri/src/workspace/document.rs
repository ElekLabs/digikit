//! The workspace document, `dk.workspace/3`: a DSP development project for one device model, on the emulator or on hardware. The
//! sections have their own files. Only version 3 is read; an older folder is refused (`TOO_OLD`).
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fmt, fs,
    path::{Component, Path, PathBuf},
};

use super::dsp::Dsp;

mod blobs;
mod emulator;
mod hardware;
mod machine;
mod target;

#[cfg(test)]
pub(crate) use emulator::Resume;
pub(crate) use emulator::{Emulator, Firmware, Origin};
pub(crate) use hardware::Hardware;
#[cfg(test)]
pub(crate) use machine::user_edited;
pub(crate) use machine::{Machine, Taken, newer};
pub(crate) use target::TargetKind;

const SCHEMA: &str = "dk.workspace/3";
pub(super) const MANIFEST: &str = "workspace.json";

/// An operation that needs the emulator section, asked of a hardware-only workspace.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NoEmulator;

impl fmt::Display for NoEmulator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("this workspace has no emulator section")
    }
}

impl From<NoEmulator> for String {
    fn from(e: NoEmulator) -> Self {
        e.to_string()
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Document {
    schema: String,
    id: String,
    name: String,
    /// The device model (a device profile id). Absent in an empty workspace: nothing is chosen yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device: Option<String>,
    /// The active target. Absent in an empty workspace; present only with a device and the section it names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target: Option<TargetKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    emulator: Option<Emulator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hardware: Option<Hardware>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dsp: Option<Dsp>,
}

impl Document {
    fn assemble(
        id: String,
        name: String,
        device: Option<String>,
        target: Option<TargetKind>,
        emulator: Option<Emulator>,
        hardware: Option<Hardware>,
        dsp: Option<Dsp>,
    ) -> Self {
        Self {
            schema: SCHEMA.into(),
            id,
            name,
            device,
            target,
            emulator,
            hardware,
            dsp,
        }
    }

    /// A workspace for the emulator, with a card of `origin` still to come.
    pub(super) fn new(
        id: String,
        name: String,
        device: String,
        firmware: Firmware,
        origin: Origin,
    ) -> Self {
        Self::assemble(
            id,
            name,
            Some(device),
            Some(TargetKind::Emulator),
            Some(Emulator::new(firmware, origin)),
            None,
            None,
        )
    }

    /// A workspace for a device on `port` alone: no firmware, card or checkpoint.
    pub(super) fn new_hardware(id: String, name: String, device: String, port: String) -> Self {
        Self::assemble(
            id,
            name,
            Some(device),
            Some(TargetKind::Hardware),
            None,
            Some(Hardware::new(port)),
            None,
        )
    }

    /// A workspace with no device and no target yet: the unsaved slot of a fresh start. The first emulator or device sets both.
    pub(super) fn new_empty(id: String, name: String) -> Self {
        Self::assemble(id, name, None, None, None, None, None)
    }

    /// No target is chosen yet (and so no device): the one question of an empty workspace.
    pub(crate) fn is_empty(&self) -> bool {
        self.target.is_none()
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    #[cfg(test)]
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn target(&self) -> Option<TargetKind> {
        self.target
    }

    pub(crate) fn emulator(&self) -> Result<&Emulator, NoEmulator> {
        self.emulator.as_ref().ok_or(NoEmulator)
    }

    pub(crate) fn emulator_mut(&mut self) -> Result<&mut Emulator, NoEmulator> {
        self.emulator.as_mut().ok_or(NoEmulator)
    }

    #[cfg(test)]
    pub(crate) fn hardware(&self) -> Option<&Hardware> {
        self.hardware.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn dsp(&self) -> Option<&Dsp> {
        self.dsp.as_ref()
    }

    // The reads of the emulator section's fields; a hardware-only workspace has none of them.

    #[cfg(test)]
    pub(crate) fn firmware(&self) -> Option<&Firmware> {
        self.emulator.as_ref().map(Emulator::firmware)
    }

    #[cfg(test)]
    pub(crate) fn checkpoint(&self) -> Option<&str> {
        self.emulator.as_ref().and_then(Emulator::checkpoint)
    }

    #[cfg(test)]
    pub(crate) fn resume(&self) -> Option<&Resume> {
        self.emulator.as_ref().and_then(Emulator::resume)
    }

    pub(super) fn open(root: &Path) -> Result<Self, String> {
        let file = asset(root, MANIFEST)?;
        Self::parse(&fs::read(&file).map_err(problem)?)
    }

    /// Read a document. Another schema (an older folder) or a target of another kind is refused.
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        Self::from_value(serde_json::from_slice(bytes).map_err(problem)?)
    }

    /// `parse` of a value the page sent: the same rules.
    pub(super) fn from_value(raw: Value) -> Result<Self, String> {
        if raw["schema"].as_str() != Some(SCHEMA) {
            return Err(TOO_OLD.into());
        }
        let doc = serde_json::from_value::<Self>(raw).map_err(problem)?;
        if doc.id.is_empty()
            || doc.device.as_deref().is_some_and(str::is_empty)
            || (!doc.is_empty() && doc.device.is_none())
            || doc.emulator.as_ref().is_some_and(|e| !e.valid())
            || doc.dsp.as_ref().is_some_and(|v| !v.valid())
            || (doc.target == Some(TargetKind::Emulator) && doc.emulator.is_none())
            || (doc.target == Some(TargetKind::Hardware) && doc.hardware.is_none())
        {
            return Err(NOT_SUPPORTED.into());
        }
        Ok(doc)
    }

    /// The bytes `persist` commits as the document.
    pub(super) fn bytes(&self) -> Result<Vec<u8>, String> {
        let mut bytes = serde_json::to_vec_pretty(self).map_err(problem)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

const NOT_SUPPORTED: &str = "not a supported Workbench workspace";
/// A folder of another version than 3 (the older formats are no longer read).
const TOO_OLD: &str =
    "This workspace was made by an older digikit and can't be opened. Create a new workspace.";

/// A file of the workspace by name: inside `root` (its canonical path), a regular file.
fn asset(root: &Path, relative: &str) -> Result<PathBuf, String> {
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

pub(super) fn problem(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests;
