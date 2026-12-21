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
        names: None,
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
    BuiltObjects::new(&root).record(false, &[], "x.dko.json", "abc", &b);
    let got = std::fs::read_to_string(root.join("out/cache/built-objects/abc/x.dko.json")).unwrap();
    assert_eq!(got, to_text(&b.dko).unwrap());
}

#[test]
fn a_content_module_or_a_define_records_nothing() {
    let root = scratch("skip");
    let b = built("abc", "cf");
    let store = BuiltObjects::new(&root);
    store.record(true, &[], "x.dko.json", "abc", &b);
    store.record(false, &["A".to_string()], "x.dko.json", "abc", &b);
    assert!(!root.join("out/cache/built-objects").exists());
}

#[test]
fn sources_that_changed_during_the_compile_record_nothing() {
    let root = scratch("changed");
    let store = BuiltObjects::new(&root);
    store.record(false, &[], "x.dko.json", "old", &built("new", "cf"));
    assert!(!root.join("out/cache/built-objects").exists());
    store.record(false, &[], "x.dko.json", "new", &built("new", "cf"));
    assert!(store.file("new", "x.dko.json").exists());
}

#[test]
fn another_build_of_the_same_hash_replaces_the_entry() {
    let root = scratch("replace");
    let store = BuiltObjects::new(&root);
    store.record(false, &[], "x.dko.json", "abc", &built("abc", "cf"));
    let second = built("abc", "sharc");
    store.record(false, &[], "x.dko.json", "abc", &second);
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
