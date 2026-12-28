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
        e.contains("3 main commits") && e.contains("objects-publish"),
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
fn a_projects_tests_folder_does_not_affect_objects() {
    for p in [
        "runtime/core/tests/boot/boot-restart.device.test.ts",
        "runtime/core/tests/boot/project.json",
        "runtime/core/tests/boot/safe-mode-key.device.test.ts",
        "runtime/core/tests/storage/card-guard.device.test.ts",
        "runtime/platform/ui/host/tests/c/views.c",
        "services/fx/tests/fixture/mod.rs",
    ] {
        assert!(!affects_objects(p), "{p}");
    }
    for p in [
        "runtime/core/boot/restart.c",
        "runtime/core/tests.toml",
        "services/fx/src/lib.rs",
        "runtime/core/src/rs/src/package/loader/tests/load.rs",
        "services/fx/src/tests/case.rs",
        "sdk/tests/canvas/cases.rs",
    ] {
        assert!(affects_objects(p), "{p}");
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

/// Run git in `dir` with a fixed identity and no hooks; its trimmed output.
fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit_file(dir: &Path, path: &str) -> String {
    std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
    std::fs::write(dir.join(path), path).unwrap();
    git_in(dir, &["add", path]);
    git_in(dir, &["commit", "-qm", path]);
    git_in(dir, &["rev-parse", "HEAD"])
}

/// A lane that changes `lane_file` and merges main twice; main's commits have an index, the lane's none. Gives the lane head and main's
/// newest commit.
fn twice_merged_lane(dir: &Path, lane_file: &str) -> (String, String) {
    git_in(dir, &["checkout", "-qb", "main"]);
    let publish = |commit: &str| {
        let file = dir.join("out/cache").join(index_path(commit));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, ix(commit).to_text().unwrap()).unwrap();
    };
    publish(&commit_file(dir, "runtime/core/a.c"));
    git_in(dir, &["checkout", "-qb", "lane"]);
    commit_file(dir, lane_file);
    let mut newest = String::new();
    for source in ["runtime/core/b.c", "runtime/core/c.c"] {
        git_in(dir, &["checkout", "-q", "main"]);
        newest = commit_file(dir, source);
        publish(&newest);
        git_in(dir, &["checkout", "-q", "lane"]);
        git_in(dir, &["merge", "-q", "--no-edit", "main"]);
    }
    git_in(dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    (git_in(dir, &["rev-parse", "HEAD"]), newest)
}

#[test]
fn a_lane_that_merged_main_takes_the_index_of_the_main_commit_it_contains() {
    let dir = repo();
    let (lane, newest) = twice_merged_lane(&dir, "docs/a.txt");
    let store = Store::open(&dir, "origin").unwrap();
    assert_eq!(store.index_at(&lane).unwrap().commit, newest);
    // after the lane is merged and main has moved on, its old head still finds the same one
    git_in(&dir, &["checkout", "-q", "main"]);
    git_in(&dir, &["merge", "-q", "--no-ff", "--no-edit", "lane"]);
    commit_file(&dir, "runtime/core/d.c");
    git_in(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    assert_eq!(store.index_at(&lane).unwrap().commit, newest);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_lane_that_changed_a_source_is_still_refused() {
    let dir = repo();
    let (lane, _) = twice_merged_lane(&dir, "runtime/core/lane.c");
    let store = Store::open(&dir, "origin").unwrap();
    let e = store.index_at(&lane).unwrap_err().to_string();
    assert!(e.contains("runtime/core/lane.c"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}
