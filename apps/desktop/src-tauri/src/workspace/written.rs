//! What a persist answers: the folder it wrote, and the emulator section as it was committed (the card's own fields are the capture's:
//! the checkpoint, the running state, the image pin). The page puts the section into its document; Rust never answers a whole document.
use super::{bundle::OpenWorkspace, document::Document, document::Emulator};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
pub(crate) struct Written {
    root: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    emulator: Option<Emulator>,
}

impl Written {
    pub(super) fn new(root: PathBuf, document: &Document) -> Self {
        Self {
            root,
            emulator: document.emulator().ok().cloned(),
        }
    }
}

impl Written {
    #[cfg(test)]
    pub(super) fn root(&self) -> &std::path::Path {
        &self.root
    }
}

impl From<&OpenWorkspace> for Written {
    fn from(open: &OpenWorkspace) -> Self {
        Self::new(open.root.clone(), &open.document)
    }
}
