//! `BuiltObjects`: the one owner of `out/cache/built-objects/<source_sha256>/<object file name>`, a copy of every core object this
//! machine really compiled, under the hash of the sources it was compiled from.
//!
//! The merge gate (tools/nx/gate-context.mjs) reads an object by hash only: the loose file in the tree says nothing about which sources
//! built it, but this folder does. A copy is recorded only after a compile in this process, never for an object found unchanged or adopted
//! from the objects store.
//!
//! The copies are NOT put in `out/cache/objects/`: `Store::object_text` prefers that folder over the published object, and a local build
//! must never shadow what CI published.

use super::{Built, EVICT_BUILT_MIN_AGE, KEEP_BUILT, evict, to_text, touch, write_object};
use std::path::{Path, PathBuf};

pub(super) struct BuiltObjects {
    dir: PathBuf,
}

impl BuiltObjects {
    pub(super) fn new(root: &Path) -> BuiltObjects {
        BuiltObjects {
            dir: root.join("out/cache/built-objects"),
        }
    }

    fn file(&self, hash: &str, name: &str) -> PathBuf {
        self.dir.join(hash).join(name)
    }

    /// Record the object a compile just made, with the text the tree file gets. Only a core object built with no extra defines is
    /// recorded. A failure is one printed line, never a failed build. An entry with other bytes for the same hash means the build is not
    /// deterministic: it is replaced, with a warning.
    ///
    /// `before` is the source hash taken before the compile. It is recorded only when it equals the hash the build wrote: a source saved
    /// during the compile is then never stored under the hash of the newer text. A source changed and changed back during the compile
    /// is not detected (equal hashes around other content).
    pub(super) fn record(
        &self,
        content: bool,
        defines: &[String],
        name: &str,
        before: &str,
        built: &Built,
    ) {
        if content || !defines.is_empty() {
            return;
        }
        let hash = &built.provenance.source_sha256;
        if before != hash {
            eprintln!(
                "note: {name}: not recorded in the built objects: its sources changed during the build"
            );
            return;
        }
        let file = self.file(hash, name);
        let result = to_text(&built.dko).and_then(|text| {
            match std::fs::read_to_string(&file) {
                Ok(old) if old == text => touch(&file),
                Ok(_) => eprintln!(
                    "warning: {name}: two builds of the sources {hash} differ (the build is not deterministic); the newer one is recorded"
                ),
                Err(_) => {}
            }
            write_object(&file, &text)
        });
        if let Err(e) = result {
            eprintln!("note: {name}: not recorded in the built objects: {e}");
        }
        evict(&self.dir, name, KEEP_BUILT, EVICT_BUILT_MIN_AGE);
    }
}

#[cfg(test)]
mod tests;
