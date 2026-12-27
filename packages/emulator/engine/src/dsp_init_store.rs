//! The stored initialised DSP states (`sharc_peer::dsp_init`) as entries of the host's snapshot store: a file each below its
//! root, published with one rename, weighed and evicted like the ready pairs.

use std::{io::Write, sync::Arc};

use sharc_peer::dsp_init::DspInitStore;

use crate::{PairStore, pair_dir::pair_staging_name};

#[cfg(test)]
mod tests;

pub(crate) struct DspInits(pub(crate) Arc<dyn PairStore>);

impl std::fmt::Debug for DspInits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DspInits({})", self.0.root().display())
    }
}

impl DspInitStore for DspInits {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.root().join(name)).ok()
    }

    fn publish(&self, name: &str, data: &[u8]) -> Result<(), String> {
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

    fn used(&self, name: &str) {
        self.0.used(&self.0.root().join(name));
    }
}
