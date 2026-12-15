use super::*;

#[test]
fn the_verdict_compares_the_hash_with_the_sidecar() {
    let side = |h: &str| format!("{{\"source_sha256\": \"{h}\"}}");
    assert_eq!(verdict("a", Some(&side("a"))), Verdict::Current);
    assert_eq!(
        verdict("a", Some(&side("b"))),
        Verdict::Stale {
            want: "a".into(),
            have: "b".into()
        }
    );
    assert_eq!(verdict("a", None), Verdict::NoSidecar { want: "a".into() });
    assert_eq!(
        verdict("a", Some("{}")),
        Verdict::NoSidecar { want: "a".into() }
    );
}

/// A fixture core module with one Rust object, in a scratch root.
fn fixture(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("pk-hashcheck-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("runtime/fixture");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("build")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.0.0\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), "// one\n").unwrap();
    std::fs::write(
        dir.join("module.toml"),
        "[module]\nid = \"core/fixture\"\ncategory = \"core\"\n\n[[object]]\npath = \"build/fixture.dko.json\"\nsources = [\"Cargo.toml\"]\n",
    )
    .unwrap();
    (root, dir)
}

#[test]
fn a_sidecar_is_current_until_a_source_changes() {
    let (root, dir) = fixture("rust");
    let want = |dir: &Path| {
        let m = manifest(dir).unwrap();
        let o = m.built().next().unwrap();
        source_hash(&Env::new(&root), dir, o, &m, None).unwrap()
    };
    let side = dir.join("build/fixture.dko.prov.json");
    std::fs::write(&side, format!("{{\"source_sha256\": \"{}\"}}", want(&dir))).unwrap();
    let got = check_module(&root, &dir).unwrap();
    assert_eq!(got[0].verdict, Some(Verdict::Current));
    // a comment edit in a source makes the committed sidecar stale
    std::fs::write(dir.join("src/lib.rs"), "// two\n").unwrap();
    let got = check_module(&root, &dir).unwrap();
    assert!(matches!(got[0].verdict, Some(Verdict::Stale { .. })));
    let _ = std::fs::remove_dir_all(&root);
}
