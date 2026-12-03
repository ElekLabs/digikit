//! The workspace document, `dk.workspace/3`: a DSP development project for one device model, on the emulator or on hardware. The
//! sections have their own files; `legacy` reads the older formats.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fmt, fs,
    io::Write,
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;

use super::dsp::Dsp;

mod attachment;
mod emulator;
mod hardware;
mod legacy;
mod target;

pub(crate) use attachment::Attachment;
pub(crate) use emulator::{Emulator, Firmware, Origin, Resume};
pub(crate) use hardware::{Hardware, LastSeen};
pub(crate) use target::TargetKind;

const SCHEMA: &str = "dk.workspace/3";
/// The names of the formats before version 3. They are read, never written.
const LEGACY_SCHEMA_V1: &str = "dk.session/1";
const LEGACY_SCHEMA_V2: &str = "dk.session/2";
const WORKSPACE_V2: &str = "dk.workspace/2";
pub(super) const MANIFEST: &str = "workspace.json";
/// The manifest of a folder written before the rename; it moves to `MANIFEST` at the next save.
pub(super) const LEGACY_MANIFEST: &str = "session.json";
pub(super) const BASE: &str = "card/base.img";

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
    /// The device model (a device profile id).
    device: String,
    target: TargetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    emulator: Option<Emulator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hardware: Option<Hardware>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dsp: Option<Dsp>,
    #[serde(default)]
    attachments: Vec<Attachment>,
}

impl Document {
    #[allow(clippy::too_many_arguments)]
    fn assemble(
        id: String,
        name: String,
        device: String,
        target: TargetKind,
        emulator: Option<Emulator>,
        hardware: Option<Hardware>,
        dsp: Option<Dsp>,
        attachments: Vec<Attachment>,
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
            attachments,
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
            device,
            TargetKind::Emulator,
            Some(Emulator::new(firmware, origin)),
            None,
            None,
            Vec::new(),
        )
    }

    /// A workspace for a device on `port` alone: no firmware, card or checkpoint.
    pub(super) fn new_hardware(id: String, name: String, device: String, port: String) -> Self {
        Self::assemble(
            id,
            name,
            device,
            TargetKind::Hardware,
            None,
            Some(Hardware::new(port)),
            None,
            Vec::new(),
        )
    }

    /// A copy of this document under a new id and name (the fork of a workspace without an emulator section).
    pub(super) fn forked(&self, id: String, name: String) -> Self {
        Self {
            id,
            name,
            ..self.clone()
        }
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub(crate) fn device(&self) -> &str {
        &self.device
    }

    pub(super) fn set_device(&mut self, device: String) {
        self.device = device;
    }

    #[cfg(test)]
    pub(crate) fn target(&self) -> TargetKind {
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

    pub(crate) fn dsp(&self) -> Option<&Dsp> {
        self.dsp.as_ref()
    }

    pub(super) fn set_dsp(&mut self, dsp: Option<Dsp>) {
        self.dsp = dsp;
    }

    pub(super) fn take_dsp(&mut self) -> Option<Dsp> {
        self.dsp.take()
    }

    pub(crate) fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// Add a file to the list; false when its path is there already.
    pub(super) fn attach(&mut self, attachment: Attachment) -> bool {
        if self
            .attachments
            .iter()
            .any(|a| a.path() == attachment.path())
        {
            return false;
        }
        self.attachments.push(attachment);
        true
    }

    /// Switch the active target and keep both sections. Switching to hardware needs a port the first time; with none given, the port
    /// the section has is kept. The emulator needs its section.
    pub(super) fn set_target(
        &mut self,
        target: TargetKind,
        port: Option<String>,
    ) -> Result<(), String> {
        match target {
            TargetKind::Emulator => {
                self.emulator()?;
            }
            TargetKind::Hardware => match (
                port.filter(|p| !p.trim().is_empty()),
                self.hardware.as_mut(),
            ) {
                (Some(port), Some(hardware)) => hardware.set_port(port),
                (Some(port), None) => self.hardware = Some(Hardware::new(port)),
                (None, Some(_)) => {}
                (None, None) => return Err("choose the port of the device".into()),
            },
        }
        self.target = target;
        Ok(())
    }

    /// Give a hardware-only workspace its emulator section (a firmware and a card still to come); the active target stays.
    pub(super) fn add_emulator(
        &mut self,
        firmware: Firmware,
        origin: Origin,
    ) -> Result<&mut Emulator, String> {
        if self.emulator.is_some() {
            return Err("this workspace has an emulator already".into());
        }
        Ok(self.emulator.insert(Emulator::new(firmware, origin)))
    }

    pub(super) fn set_restore_checkpoint(&mut self, restore: bool) -> Result<(), NoEmulator> {
        self.emulator_mut()?.set_restore_checkpoint(restore);
        Ok(())
    }

    pub(super) fn set_last_seen(&mut self, seen: LastSeen) -> Result<(), String> {
        self.hardware
            .as_mut()
            .ok_or("this workspace has no hardware section")?
            .set_last_seen(seen);
        Ok(())
    }

    // The reads of the emulator section's fields; a hardware-only workspace has none of them.

    #[cfg(test)]
    pub(crate) fn firmware(&self) -> Option<&Firmware> {
        self.emulator.as_ref().map(Emulator::firmware)
    }

    pub(crate) fn checkpoint(&self) -> Option<&str> {
        self.emulator.as_ref().and_then(Emulator::checkpoint)
    }

    pub(crate) fn base_sha256(&self) -> Option<&str> {
        self.emulator.as_ref().and_then(Emulator::base_sha256)
    }

    #[cfg(test)]
    pub(crate) fn resume(&self) -> Option<&Resume> {
        self.emulator.as_ref().and_then(Emulator::resume)
    }

    #[cfg(test)]
    pub(crate) fn live_resume(&self) -> Option<&Resume> {
        self.emulator.as_ref().and_then(Emulator::live_resume)
    }

    pub(super) fn open(root: &Path) -> Result<Self, String> {
        let file = asset(root, MANIFEST).or_else(|_| asset(root, LEGACY_MANIFEST))?;
        Self::parse(&fs::read(&file).map_err(problem)?)
    }

    /// Read a document; the older formats and the legacy names migrate on the way in. A target or schema of another kind is refused.
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let raw: Value = serde_json::from_slice(bytes).map_err(problem)?;
        let schema = raw["schema"].as_str().map(str::to_string);
        let doc = match schema.as_deref() {
            Some(SCHEMA) => serde_json::from_value::<Self>(raw).map_err(problem)?,
            Some(old @ (LEGACY_SCHEMA_V1 | LEGACY_SCHEMA_V2 | WORKSPACE_V2)) => {
                serde_json::from_value::<legacy::Old>(raw)
                    .map_err(problem)?
                    .migrate(old == LEGACY_SCHEMA_V1)
            }
            _ => return Err(NOT_SUPPORTED.into()),
        };
        if doc.id.is_empty()
            || doc.device.is_empty()
            || doc.emulator.as_ref().is_some_and(|e| !e.valid())
            || doc.dsp.as_ref().is_some_and(|v| !v.valid())
            || (doc.target == TargetKind::Emulator && doc.emulator.is_none())
            || (doc.target == TargetKind::Hardware && doc.hardware.is_none())
        {
            return Err(NOT_SUPPORTED.into());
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
        self.checkpoint()
            .map(|sha| {
                let file = asset(root, &format!("card/{sha}.overlay"))?;
                let bytes = fs::read(&file).map_err(problem)?;
                if digi_control::firmware::sha256_hex(&bytes) != sha {
                    return Err("saved card checkpoint failed its checksum".into());
                }
                Ok(file)
            })
            .transpose()
    }
}

const NOT_SUPPORTED: &str = "not a supported Workbench workspace";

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
