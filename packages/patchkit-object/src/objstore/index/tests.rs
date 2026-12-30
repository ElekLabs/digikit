use super::*;

fn ix(commit: &str) -> Index {
    Index {
        commit: commit.into(),
        objects: BTreeMap::new(),
    }
}

fn history(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("c{i}")).collect()
}

/// `pick` over a history where only `have` carry an index and `paths` is what differs between any two commits.
fn run(have: &[&str], paths: &[&str], limit: usize, n: usize) -> Result<Index> {
    pick(
        &history(n),
        |c| Ok(have.contains(&c).then(|| ix(c))),
        |_, _| Ok(paths.iter().map(|p| p.to_string()).collect()),
        limit,
    )
}

#[test]
fn the_index_of_the_commit_itself_stands() {
    assert_eq!(
        run(&["c0", "c2"], &["runtime/a.rs"], 5, 6).unwrap().commit,
        "c0"
    );
}

#[test]
fn an_older_index_stands_when_only_documents_changed_since() {
    let got = run(&["c3"], &["docs/a.md", "apps/web/x.ts", "tests/t.rs"], 5, 6).unwrap();
    assert_eq!(got.commit, "c3");
}

#[test]
fn an_older_index_never_stands_for_a_changed_source() {
    let e = run(&["c3"], &["docs/a.md", "runtime/core/x.rs"], 5, 6)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("no objects index for c0")
            && e.contains("c3")
            && e.contains("runtime/core/x.rs"),
        "{e}"
    );
}

#[test]
fn an_index_past_the_limit_is_not_looked_for() {
    let e = run(&["c5"], &[], 3, 6).unwrap_err().to_string();
    assert!(
        e.contains("3 first-parent ancestors") && e.contains("objects-publish"),
        "{e}"
    );
}

#[test]
fn a_history_without_any_index_fails_loudly() {
    assert!(run(&[], &[], 5, 2).is_err());
    assert!(run(&[], &[], 5, 0).is_err());
}

struct Fixed(Option<&'static str>);
impl Keys for Fixed {
    fn computed(&self, _: &Path) -> Option<String> {
        self.0.map(str::to_string)
    }
}

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pk-peek-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(dir.join("runtime/core/build")).unwrap();
    let ok = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(ok.success());
    dir
}

#[test]
fn a_computed_key_needs_no_index() {
    let dir = repo();
    let store = Store::open(&dir, "origin").unwrap();
    let object = dir.join("runtime/core/build/x.dko.json");
    assert_eq!(store.peek_key(&object, &Fixed(Some("abc"))).unwrap(), "abc");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_computed_key_and_no_index_fails_loudly() {
    let dir = repo();
    let store = Store::open(&dir, "origin").unwrap();
    let object = dir.join("runtime/core/build/x.dko.json");
    assert!(store.peek_key(&object, &Fixed(None)).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn object_build_output_never_affects_objects() {
    for p in [
        "runtime/platform/input/build/key-release.dko.json",
        "runtime/platform/input/build/key-release.dko.prov.json",
        "runtime/platform/input/build/key-release.dko.prov.tmp5054",
        "services/x/build/y.dko.json.tmp-12-3",
    ] {
        assert!(!affects_objects(p), "{p}");
    }
    assert!(affects_objects("runtime/platform/input/key-release.c"));
    assert!(affects_objects(
        "runtime/platform/input/build/gen/input-dn2.inc"
    ));
}

#[test]
fn what_no_object_build_reaches_does_not_affect_objects() {
    for p in [
        "packages/emulator/control/src/snapshot_store/boot_lock/tests.rs",
        "packages/emulator/engine/src/lib.rs",
        "packages/workbench-core/src/index.ts",
        "docs/LAYOUT.md",
    ] {
        assert!(!affects_objects(p), "{p}");
    }
}

#[test]
fn what_an_object_build_reads_affects_objects() {
    for p in [
        "packages/emulator/coldfire/src/lib.rs",
        "packages/emulator/sharc-rt/src/lib.rs",
        "packages/patchkit/src/main.rs",
        "runtime/core/src/rs/src/hash32/tests.rs",
        "runtime/core/lifecycle/src/tests.rs",
        "sdk/include/dk.h",
        "sdk/decl/runtime.toml",
        "Cargo.lock",
    ] {
        assert!(affects_objects(p), "{p}");
    }
}
