//! A location: a folder that holds one workspace. A workspace folder (the user's), the unsaved slot, or a working folder (the app's own
//! folder for the work of a saved workspace that is not saved yet). All three have the same layout; this is the one owner of it.
use super::{
    base_hash::BaseHash,
    blob::Blob,
    document::{Document, MANIFEST, problem},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The card base image of a folder written before the base was named by its hash. It is read; the first `persist` writes the base under
/// its hash and sweeps this file.
pub(super) const LEGACY_BASE: &str = "card/base.img";

#[derive(Clone, Debug)]
pub(super) struct Location {
    root: PathBuf,
    /// Where the hash of the legacy base is kept (none: not kept).
    hashes: BaseHash,
}

impl Location {
    pub(super) fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            hashes: BaseHash::default(),
        }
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

    /// This location with the hash of its legacy base kept in the working folder `working`.
    pub(super) fn hashed_in(mut self, working: &Path) -> Self {
        self.hashes = BaseHash::in_folder(working);
        self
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

    /// The places of `blob` here if it is all here: a symbolic link is not a blob. A base written before the hash names are is found as
    /// well, when its content is the base asked for.
    pub(super) fn find(&self, blob: &Blob) -> Option<Vec<PathBuf>> {
        self.found(blob.parts()).or_else(|| match blob {
            Blob::Base(sha) => self
                .found(vec![LEGACY_BASE.into()])
                .filter(|files| self.hashes.of(&files[0]).is_ok_and(|have| &have == sha)),
            _ => None,
        })
    }

    /// The hash of the legacy base here, when there is one (kept; see `BaseHash`).
    pub(super) fn legacy_base_sha256(&self) -> Option<std::io::Result<String>> {
        let file = self.found(vec![LEGACY_BASE.into()])?.remove(0);
        Some(self.hashes.of(&file))
    }

    fn found(&self, parts: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
        let found: Vec<_> = parts.iter().map(|p| self.root.join(p)).collect();
        found
            .iter()
            .all(|p| fs::symlink_metadata(p).is_ok_and(|m| !m.file_type().is_symlink()))
            .then_some(found)
    }

    /// Whether a mount can find `blob` here (a legacy base counts).
    pub(super) fn has(&self, blob: &Blob) -> bool {
        self.find(blob).is_some()
    }

    /// Whether `blob` is here under its own name: what `persist` needs not to write it.
    pub(super) fn holds(&self, blob: &Blob) -> bool {
        self.present(blob.parts())
    }

    fn present(&self, parts: Vec<PathBuf>) -> bool {
        self.found(parts).is_some()
    }

    /// A file of the workspace by its name in the document (`attachments/...`): inside this folder, a regular file.
    pub(super) fn asset(&self, relative: &str) -> Result<PathBuf, String> {
        super::document::asset(&self.root.canonicalize().map_err(problem)?, relative)
    }

    /// Create the folder and its blob folders (what `persist` puts into).
    pub(super) fn create(&self) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(problem)
    }
}
