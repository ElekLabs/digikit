//! A location: a folder that holds one workspace. A workspace folder (the user's), the unsaved slot, or a working folder (the app's own
//! folder for the work of a saved workspace that is not saved yet). All three have the same layout; this is the one owner of it.
use super::{
    blob::Blob,
    document::{Document, MANIFEST, problem},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub(super) struct Location {
    root: PathBuf,
}

impl Location {
    pub(super) fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The working folder of the workspace `id` under the app's workspaces folder. An id that is not one plain folder name is refused: it
    /// comes from the page.
    pub(super) fn working(workspaces: &Path, id: &str) -> Result<Self, String> {
        let plain = !id.is_empty()
            && id != "."
            && id != ".."
            && !id.contains(['/', '\\', ':'])
            && !id.chars().any(char::is_control);
        if !plain {
            return Err("invalid workspace id".into());
        }
        Ok(Self::new(workspaces.join("working").join(id)))
    }

    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    pub(super) fn document_file(&self) -> PathBuf {
        self.root.join(MANIFEST)
    }

    pub(super) fn exists(&self) -> bool {
        self.root.is_dir()
    }

    /// The document stored here.
    pub(super) fn read_document(&self) -> Result<Document, String> {
        Document::open(&self.root.canonicalize().map_err(problem)?)
    }

    /// The places of `blob` here if it is all here: a symbolic link is not a blob.
    pub(super) fn find(&self, blob: &Blob) -> Option<Vec<PathBuf>> {
        self.found(blob.parts())
    }

    fn found(&self, parts: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
        let found: Vec<_> = parts.iter().map(|p| self.root.join(p)).collect();
        found
            .iter()
            .all(|p| fs::symlink_metadata(p).is_ok_and(|m| !m.file_type().is_symlink()))
            .then_some(found)
    }

    /// Whether `blob` is here under its own name: what `persist` needs not to write it, and a mount needs to find it.
    pub(super) fn has(&self, blob: &Blob) -> bool {
        self.find(blob).is_some()
    }

    /// Create the folder and its blob folders (what `persist` puts into).
    pub(super) fn create(&self) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(problem)
    }
}
