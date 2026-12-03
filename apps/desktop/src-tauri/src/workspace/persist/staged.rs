//! A new location (a new workspace, a Save As, the unsaved slot's replacement): built in a staging folder next to the target, then
//! renamed into place. The target must not exist, and a failure leaves nothing behind.
use super::persist;
use crate::workspace::{
    blob::Disk,
    document::{Document, problem},
    location::Location,
    source::Source,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

pub(in crate::workspace) struct Staged {
    dir: TempDir,
    target: PathBuf,
}

impl Staged {
    /// A staging folder next to `target`, which must not exist yet and must have a parent folder.
    pub(in crate::workspace) fn begin(target: &Path) -> Result<Self, String> {
        let parent = target
            .parent()
            .ok_or("pick a parent folder")?
            .canonicalize()
            .map_err(problem)?;
        let leaf = target
            .file_name()
            .ok_or("pick a new workspace folder name")?;
        let target = parent.join(leaf);
        if target.exists() {
            return Err("choose a new folder name; Save As does not overwrite workspaces".into());
        }
        let dir = tempfile::Builder::new()
            .prefix(".digikit-workspace-")
            .tempdir_in(&parent)
            .map_err(problem)?;
        Ok(Self { dir, target })
    }

    /// The name of the staging folder: the id a workspace made here gets.
    pub(in crate::workspace) fn id(&self) -> String {
        self.dir
            .path()
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    pub(in crate::workspace) fn location(&self) -> Location {
        Location::new(self.dir.path())
    }

    /// Persist `document` into the staging folder and rename it to the target. The place of the new location comes back.
    pub(in crate::workspace) fn finish(
        self,
        document: &Document,
        sources: &[Source],
    ) -> Result<PathBuf, String> {
        persist(&Disk, &self.location(), document, sources, &[])?;
        if self.target.exists() {
            return Err("choose a new folder name; Save As does not overwrite workspaces".into());
        }
        let staged = self.dir.keep();
        fs::rename(&staged, &self.target).map_err(|e| {
            let _ = fs::remove_dir_all(&staged);
            problem(e)
        })?;
        Ok(self.target)
    }
}
