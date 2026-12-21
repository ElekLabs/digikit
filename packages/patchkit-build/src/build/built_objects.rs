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
    pub(super) fn record(&self, content: bool, defines: &[String], name: &str, built: &Built) {
        if content || !defines.is_empty() {
            return;
        }
        let hash = &built.provenance.source_sha256;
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
mod tests {
    use super::*;
    use crate::dko::{Dko, Provenance};

    fn built(hash: &str, arch: &str) -> Built {
        Built {
            dko: Dko {
                format: 1,
                arch: arch.into(),
                toolchain: Default::default(),
                sections: vec![],
                symbols: vec![],
                relocs: vec![],
            },
            provenance: Provenance {
                source_sha256: hash.into(),
                cflags: None,
            },
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pk-built-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_core_object_is_recorded_under_its_source_hash_with_the_tree_text() {
        let root = scratch("record");
        let b = built("abc", "cf");
        BuiltObjects::new(&root).record(false, &[], "x.dko.json", &b);
        let got =
            std::fs::read_to_string(root.join("out/cache/built-objects/abc/x.dko.json")).unwrap();
        assert_eq!(got, to_text(&b.dko).unwrap());
    }

    #[test]
    fn a_content_module_or_a_define_records_nothing() {
        let root = scratch("skip");
        let b = built("abc", "cf");
        let store = BuiltObjects::new(&root);
        store.record(true, &[], "x.dko.json", &b);
        store.record(false, &["A".to_string()], "x.dko.json", &b);
        assert!(!root.join("out/cache/built-objects").exists());
    }

    #[test]
    fn another_build_of_the_same_hash_replaces_the_entry() {
        let root = scratch("replace");
        let store = BuiltObjects::new(&root);
        store.record(false, &[], "x.dko.json", &built("abc", "cf"));
        let second = built("abc", "sharc");
        store.record(false, &[], "x.dko.json", &second);
        let got = std::fs::read_to_string(store.file("abc", "x.dko.json")).unwrap();
        assert_eq!(got, to_text(&second.dko).unwrap());
    }

    #[test]
    fn eviction_keeps_the_newest_entries_of_an_old_folder() {
        let root = scratch("evict");
        let store = BuiltObjects::new(&root);
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(10 * 86400);
        for i in 0..(KEEP_BUILT + 2) {
            let f = store.file(&format!("h{i}"), "x.dko.json");
            write_object(&f, "{}").unwrap();
            let t = old + std::time::Duration::from_secs(i as u64);
            std::fs::File::options()
                .append(true)
                .open(&f)
                .unwrap()
                .set_modified(t)
                .unwrap();
        }
        evict(&store.dir, "x.dko.json", KEEP_BUILT, EVICT_BUILT_MIN_AGE);
        assert!(!store.file("h0", "x.dko.json").exists());
        assert!(!store.file("h1", "x.dko.json").exists());
        assert!(
            store
                .file(&format!("h{}", KEEP_BUILT + 1), "x.dko.json")
                .exists()
        );
        assert!(store.file("h2", "x.dko.json").exists());
    }
}
