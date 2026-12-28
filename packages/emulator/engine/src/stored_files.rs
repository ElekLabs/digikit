//! Single files below the root of the host's snapshot store: published with one rename, weighed and evicted like the ready pairs.

use std::{io::Write, sync::Arc};

use crate::{PairStore, pair_dir::pair_staging_name};

#[cfg(test)]
mod tests;

pub(crate) struct StoredFiles(Arc<dyn PairStore>);

impl std::fmt::Debug for StoredFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StoredFiles({})", self.0.root().display())
    }
}

impl StoredFiles {
    pub(crate) fn new(store: Arc<dyn PairStore>) -> Self {
        Self(store)
    }

    /// The bytes of the file `name`, if it can be read.
    pub(crate) fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.root().join(name)).ok()
    }

    /// Publish `data` as the file `name` in one step, replacing one that is there.
    pub(crate) fn publish(&self, name: &str, data: &[u8]) -> Result<(), String> {
        let root = self.0.root();
        let entry = root.join(name);
        // a name the store's cleanup takes for a leftover when this process dies before the rename
        let staging = root.join(pair_staging_name(name));
        let written = std::fs::create_dir_all(&root)
            .and_then(|()| std::fs::File::create_new(&staging))
            .and_then(|mut file| file.write_all(data))
            .and_then(|()| std::fs::rename(&staging, &entry));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&staging);
            return Err(format!("{}: {e}", entry.display()));
        }
        self.0.evict_except(&entry);
        Ok(())
    }

    /// The file `name` was reused now (orders the eviction).
    pub(crate) fn used(&self, name: &str) {
        self.0.used(&self.0.root().join(name));
    }
}
