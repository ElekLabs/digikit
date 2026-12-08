//! What a persist answers: the folder it wrote, and the machine fields as they were committed (`document/machine.rs`: the checkpoint, the
//! running state, the image pin). The page copies them verbatim onto its document; Rust never answers a whole document.
use super::{
    bundle::OpenWorkspace,
    document::{Document, Machine},
};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
pub(crate) struct Written {
    root: PathBuf,
    /// None for a workspace with no emulator section: it has no machine fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    machine: Option<Machine>,
}

impl Written {
    pub(super) fn new(root: PathBuf, document: &Document) -> Self {
        Self {
            root,
            machine: document.emulator().ok().map(|e| e.machine()),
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
