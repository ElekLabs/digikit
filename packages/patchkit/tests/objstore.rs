//! The objects store over a scratch git repository: publish adds files and never changes one; a reader gets an object by the hash
//! in its committed sidecar; the module library reads through the store.
use patchkit::dko::{Names, Origin, names_path, origin_path};
use patchkit::module::Library;
use patchkit::objstore::{Store, publish::Outcome};
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// A work repository with a remote `origin` (bare) and the fixture module `storage-fault-proof` under `mods/`.
struct Scratch {
    _dir: tempfile::TempDir,
    origin: PathBuf,
    work: PathBuf,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = tempfile::tempdir().unwrap();
        let origin = dir.path().join("origin.git");
        let work = dir.path().join("work");
        std::fs::create_dir_all(&work).unwrap();
        git(
            dir.path(),
            &["init", "--bare", "--quiet", origin.to_str().unwrap()],
        );
        git(&work, &["init", "--quiet"]);
        git(
            &work,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/modules/storage-fault-proof");
        // the fixture's object is in the repository's own store, not in a fresh checkout
        patchkit::dko::read_object(&src.join("build/storage-fault.dko.json")).unwrap();
        let dst = work.join("mods/storage-fault-proof");
        copy_dir(&src, &dst);
        Scratch {
            _dir: dir,
            origin,
            work,
        }
    }
    fn module(&self) -> PathBuf {
        self.work.join("mods")
    }
    fn object(&self) -> PathBuf {
        self.work
            .join("mods/storage-fault-proof/build/storage-fault.dko.json")
    }
    fn store(&self) -> Store {
        Store::open(&self.work, "origin").unwrap()
    }
    /// Does the origin note say the file is the build its sidecar names?
    fn noted(&self) -> bool {
        let want = patchkit::objstore::wanted(&self.object()).unwrap();
        Origin::holds(
            &self.object(),
            &std::fs::read(self.object()).unwrap(),
            &want,
        )
    }
    fn branch_commits(&self) -> usize {
        git(&self.origin, &["rev-list", "--count", "objects"])
            .parse()
            .unwrap()
    }
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

#[test]
fn a_missing_object_is_fetched_by_the_hash_of_its_sidecar() {
    let s = Scratch::new();
    let text = std::fs::read_to_string(s.object()).unwrap();
    s.store().publish(&[s.object()], true).unwrap();
    std::fs::remove_file(s.object()).unwrap();
    assert_eq!(s.store().object_text(&s.object()).unwrap(), text);
    // the second read comes from the local cache, with the remote gone
    git(&s.work, &["remote", "remove", "origin"]);
    assert_eq!(s.store().object_text(&s.object()).unwrap(), text);
}

#[test]
fn an_object_the_sidecar_does_not_name_fails_clearly() {
    let s = Scratch::new();
    s.store().publish(&[s.object()], true).unwrap();
    std::fs::remove_file(s.object()).unwrap();
    let side = s
        .work
        .join("mods/storage-fault-proof/build/storage-fault.dko.prov.json");
    let t = std::fs::read_to_string(&side).unwrap();
    let hash = serde_json::from_str::<serde_json::Value>(&t).unwrap()["source_sha256"]
        .as_str()
        .unwrap()
        .to_string();
    std::fs::write(&side, t.replace(&hash, &"0".repeat(64))).unwrap();
    let e = s.store().object_text(&s.object()).unwrap_err().to_string();
    assert!(
        e.contains("objects store has none") && e.contains(&"0".repeat(64)),
        "{e}"
    );
}

#[test]
fn the_module_library_reads_through_the_store() {
    let s = Scratch::new();
    s.store().publish(&[s.object()], true).unwrap();
    let published = std::fs::read_to_string(s.object()).unwrap();
    // a missing file is fetched
    std::fs::remove_file(s.object()).unwrap();
    let lib = Library::scan_in(None, &s.module(), false).unwrap();
    assert_eq!(
        lib.get("core/storage-fault-proof").unwrap().objects.len(),
        1
    );
    // a file left over from other sources (a pull changed the sidecar) is replaced by the store's build
    std::fs::write(s.object(), "{}").unwrap();
    Library::scan_in(None, &s.module(), false).unwrap();
    assert_eq!(std::fs::read_to_string(s.object()).unwrap(), published);
    assert!(s.noted());
}

#[test]
fn an_unpublished_local_build_stands_only_with_its_note() {
    let s = Scratch::new();
    // nothing published: the file in the tree is the build, and its note says so
    assert!(s.noted());
    let lib = Library::scan_in(None, &s.module(), false).unwrap();
    assert_eq!(
        lib.get("core/storage-fault-proof").unwrap().objects.len(),
        1
    );
    // a file without a note (restored, copied) is unknown: the error names the object, the wanted hash and what is found
    std::fs::remove_file(origin_path(&s.object()).unwrap()).unwrap();
    let want = patchkit::objstore::wanted(&s.object()).unwrap();
    let e = Library::scan_in(None, &s.module(), false)
        .map(|_| ())
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("storage-fault.dko.json")
            && e.contains(&want)
            && e.contains("without an origin note"),
        "{e}"
    );
    // and without the file there is nothing to read
    std::fs::remove_file(s.object()).unwrap();
    assert!(Library::scan_in(None, &s.module(), false).is_err());
}

#[test]
fn a_new_sidecar_beside_an_old_file_is_replaced_by_the_store_with_a_note() {
    let s = Scratch::new();
    s.store().publish(&[s.object()], true).unwrap();
    let published = std::fs::read_to_string(s.object()).unwrap();
    // another checkout left an old file and its note; the sidecar here names the published build
    std::fs::write(s.object(), "{\"old\": 1}").unwrap();
    Origin::write(&s.object(), &"0".repeat(64), b"{\"old\": 1}").unwrap();
    assert!(!s.noted());
    assert_eq!(patchkit::dko::read_object(&s.object()).unwrap(), published);
    assert_eq!(std::fs::read_to_string(s.object()).unwrap(), published);
    assert!(s.noted());
    // the next read leaves both files alone
    let stamp = |f: &Path| std::fs::metadata(f).unwrap().modified().unwrap();
    let (a, b) = (
        stamp(&s.object()),
        stamp(&origin_path(&s.object()).unwrap()),
    );
    std::thread::sleep(std::time::Duration::from_millis(20));
    patchkit::dko::read_object(&s.object()).unwrap();
    assert_eq!(
        (a, b),
        (
            stamp(&s.object()),
            stamp(&origin_path(&s.object()).unwrap())
        )
    );
}

#[test]
fn a_rust_object_comes_back_from_the_store_with_its_names_and_its_note() {
    let s = Scratch::new();
    // a canonical Rust object records its compiler and has a names sidecar tied to the file
    let text = std::fs::read_to_string(s.object()).unwrap().replacen(
        "\"toolchain\": {",
        "\"toolchain\": {\"rustc\": \"nightly\", ",
        1,
    );
    assert!(text.contains("\"rustc\":"));
    std::fs::write(s.object(), &text).unwrap();
    let want = patchkit::objstore::wanted(&s.object()).unwrap();
    Origin::write(&s.object(), &want, text.as_bytes()).unwrap();
    let names = Names::new([("a".to_string(), "b".to_string())].into()).tied_to(&text);
    let side = names_path(&s.object()).unwrap();
    std::fs::write(&side, serde_json::to_string(&names).unwrap()).unwrap();
    s.store().publish(&[s.object()], true).unwrap();
    for f in [s.object(), side.clone(), origin_path(&s.object()).unwrap()] {
        std::fs::remove_file(f).unwrap();
    }
    s.store().object_text(&s.object()).unwrap();
    assert!(s.noted() && side.is_file());
    assert_eq!(Names::read(&s.object()).unwrap().sections["a"], "b");
}

#[test]
fn publish_refuses_a_file_that_is_not_the_build_of_its_sidecar() {
    let s = Scratch::new();
    std::fs::write(s.object(), "{\"old\": 1}").unwrap();
    let e = s
        .store()
        .publish(&[s.object()], true)
        .unwrap_err()
        .to_string();
    assert!(e.contains("not published") && e.contains("found"), "{e}");
}

#[test]
fn publish_only_adds_and_refuses_to_overwrite() {
    let s = Scratch::new();
    // a dry run writes nothing
    let r = s.store().publish(&[s.object()], false).unwrap();
    assert_eq!(r[0].1, Outcome::New);
    assert!(
        Command::new("git")
            .arg("-C")
            .arg(&s.origin)
            .args(["rev-parse", "--verify", "--quiet", "objects"])
            .status()
            .unwrap()
            .code()
            == Some(1)
    );
    // the first publish makes the branch; the same files again add nothing
    s.store().publish(&[s.object()], true).unwrap();
    assert_eq!(s.branch_commits(), 1);
    let again = s.store().publish(&[s.object()], true).unwrap();
    assert_eq!(again[0].1, Outcome::Present);
    assert_eq!(s.branch_commits(), 1);
    // other bytes under the same hash are refused, and the branch is unchanged
    let head = git(&s.origin, &["rev-parse", "objects"]);
    let mut t = std::fs::read_to_string(s.object()).unwrap();
    t.push('\n');
    std::fs::write(s.object(), &t).unwrap();
    let want = patchkit::objstore::wanted(&s.object()).unwrap();
    Origin::write(&s.object(), &want, t.as_bytes()).unwrap();
    let e = s
        .store()
        .publish(&[s.object()], true)
        .unwrap_err()
        .to_string();
    assert!(e.contains("only adds"), "{e}");
    assert_eq!(git(&s.origin, &["rev-parse", "objects"]), head);
    // a new hash is a new commit on top of the old one
    let side = s
        .work
        .join("mods/storage-fault-proof/build/storage-fault.dko.prov.json");
    let p = std::fs::read_to_string(&side).unwrap();
    let hash = serde_json::from_str::<serde_json::Value>(&p).unwrap()["source_sha256"]
        .as_str()
        .unwrap()
        .to_string();
    std::fs::write(&side, p.replace(&hash, &"1".repeat(64))).unwrap();
    Origin::write(&s.object(), &"1".repeat(64), t.as_bytes()).unwrap();
    s.store().publish(&[s.object()], true).unwrap();
    assert_eq!(s.branch_commits(), 2);
    assert_eq!(git(&s.origin, &["rev-parse", "objects~1"]), head);
}

#[cfg(unix)]
#[test]
fn a_checkout_that_cannot_be_written_still_reads_the_stores_object() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new();
    s.store().publish(&[s.object()], true).unwrap();
    let published = std::fs::read_to_string(s.object()).unwrap();
    std::fs::write(s.object(), "{\"old\": 1}").unwrap();
    let dir = s.object().parent().unwrap().to_path_buf();
    let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    let read = patchkit::dko::read_object(&s.object());
    mode(0o755);
    // the object is right, only recording it failed: the text comes back (with a warning on stderr)
    assert_eq!(read.unwrap(), published);
}

#[test]
fn without_a_store_a_file_is_used_as_it_is_and_nothing_is_invented() {
    // a copied module outside any repository: a sidecar, no note, no store to ask
    let dir = tempfile::tempdir().unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/modules/storage-fault-proof");
    let dst = dir.path().join("copy");
    copy_dir(&src, &dst);
    let object = dst.join("build/storage-fault.dko.json");
    let text = std::fs::read_to_string(&object).unwrap();
    let _ = std::fs::remove_file(origin_path(&object).unwrap());
    assert_eq!(patchkit::dko::read_object(&object).unwrap(), text);
    assert!(origin_path(&object).is_some_and(|n| !n.exists()));
    // no store (`DIGI_OBJECT_STORE=off` is the same answer): the file is used; no file is no object
    let want = patchkit::objstore::wanted(&object).unwrap();
    assert_eq!(
        patchkit::objstore::current_text(&object, &want, None).unwrap(),
        Some(text)
    );
    std::fs::remove_file(&object).unwrap();
    assert_eq!(
        patchkit::objstore::current_text(&object, &want, None).unwrap(),
        None
    );
}

/// A fake builder that says the sources of every object hash to `0`.
struct Computed(Option<String>);

impl patchkit::keys::Keys for Computed {
    fn computed(&self, _object: &Path) -> Option<String> {
        self.0.clone()
    }
}

/// The scratch repository with its fixture object moved to a core path (`runtime/.../build/`), where the store judges keys itself.
fn core_scratch() -> (Scratch, PathBuf) {
    let s = Scratch::new();
    let dir = s.work.join("runtime/fixture/build");
    std::fs::create_dir_all(&dir).unwrap();
    let obj = dir.join("storage-fault.dko.json");
    std::fs::copy(s.object(), &obj).unwrap();
    for name in [
        "storage-fault.dko.prov.json",
        "storage-fault.dko.origin.json",
    ] {
        std::fs::copy(s.object().with_file_name(name), dir.join(name)).unwrap();
    }
    (s, obj)
}

#[test]
fn a_stale_local_sidecar_is_refused_when_the_sources_hash_elsewhere() {
    let (s, obj) = core_scratch();
    let e = s
        .store()
        .object_text_with(&obj, &Computed(Some("f".repeat(64))))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("build this module with the toolchain") && e.contains(&"f".repeat(64)),
        "{e}"
    );
}

#[test]
fn a_local_sidecar_the_sources_vouch_for_stands() {
    let (s, obj) = core_scratch();
    let hash = patchkit::dko::Provenance::read(&obj).unwrap().source_sha256;
    let text = s
        .store()
        .object_text_with(&obj, &Computed(Some(hash)))
        .unwrap();
    assert_eq!(text, std::fs::read_to_string(&obj).unwrap());
}

#[test]
fn no_computable_hash_and_no_index_refuses_instead_of_trusting_the_sidecar() {
    let (s, obj) = core_scratch();
    let e = s
        .store()
        .object_text_with(&obj, &Computed(None))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("not in the repository") || e.contains("merge") || e.contains("index"),
        "{e}"
    );
}

/// A fake builder: the sources of the fixture object hash to `fixture`, those of any other object to a hash the store does not hold.
struct ByPath {
    fixture: String,
}

impl patchkit::keys::Keys for ByPath {
    fn computed(&self, object: &Path) -> Option<String> {
        Some(if object.to_string_lossy().contains("/fixture/") {
            self.fixture.clone()
        } else {
            "e".repeat(64)
        })
    }
}

#[test]
fn fetch_without_arguments_asks_for_the_objects_of_the_list_by_their_computed_keys() {
    let (s, obj) = core_scratch();
    let hash = patchkit::dko::Provenance::read(&obj).unwrap().source_sha256;
    let text = std::fs::read_to_string(&obj).unwrap();
    s.store().publish(std::slice::from_ref(&obj), true).unwrap();
    // an object built here that no manifest lists: the list decides, so it is not asked for
    let stray = s.work.join("runtime/stray/build/other.dko.json");
    std::fs::create_dir_all(stray.parent().unwrap()).unwrap();
    for name in ["other.dko.json", "other.dko.prov.json"] {
        let from = obj.with_file_name(name.replace("other", "storage-fault"));
        std::fs::copy(from, stray.with_file_name(name)).unwrap();
    }
    // an empty tree for the listed object: no file, no sidecar, no note, and the remote has no index of any commit
    for name in [
        "storage-fault.dko.json",
        "storage-fault.dko.prov.json",
        "storage-fault.dko.origin.json",
    ] {
        let _ = std::fs::remove_file(obj.with_file_name(name));
    }
    let list = || {
        Ok(vec![
            "runtime/fixture/build/storage-fault.dko.json".to_string(),
        ])
    };
    let keys = ByPath { fixture: hash };
    patchkit::objstore::publish::run(&s.work, &["fetch".to_string()], &keys, &list).unwrap();
    assert_eq!(std::fs::read_to_string(&obj).unwrap(), text);
    // a listed object the store does not hold fails loudly
    let list = || Ok(vec!["runtime/stray/build/other.dko.json".to_string()]);
    let e = patchkit::objstore::publish::run(&s.work, &["fetch".to_string()], &keys, &list)
        .unwrap_err()
        .to_string();
    assert!(e.contains("build this module with the toolchain"), "{e}");
}
