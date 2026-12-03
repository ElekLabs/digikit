use super::*;
use crate::workspace::{
    blob::Disk,
    bundle::tests::{BASE_BYTES, base_sha, document, edited, fixture, legacy_fixture},
    capture::{Mode, capture},
};
use std::{cell::Cell, collections::BTreeMap, path::Path, time::Duration};

/// Every file under `dir` by relative name, with its bytes: what two persists must agree on.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, into);
            } else {
                let name = path.strip_prefix(root).unwrap().display().to_string();
                into.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    let mut into = BTreeMap::new();
    walk(dir, dir, &mut into);
    into
}

/// Make a file look as old as an orphan left by an earlier run, so the sweep may take it.
fn age(path: &Path) {
    let old = std::time::SystemTime::now() - Duration::from_secs(3600);
    // a folder opens for reading only
    fs::File::open(path).unwrap().set_modified(old).unwrap();
}

fn held_base(dir: &Path) -> Source<'static> {
    let file = dir.join("held-base");
    fs::write(&file, BASE_BYTES).unwrap();
    Source::Held(Blob::Base(base_sha()), file)
}

/// A document with an overlay (a capture of a card with `bytes`), an attachment held by the caller, and the base.
struct Version {
    document: Document,
    capture: crate::workspace::capture::Capture,
    attachment: Source<'static>,
}

fn version(scratch: &Path, bytes: &[u8], attachment: &[u8]) -> Version {
    let card = crate::workspace::bundle::tests::Card::new(&"0".repeat(64), bytes);
    let mut document = document();
    let captured = capture(
        &card,
        Path::new("live"),
        Mode::Overlay,
        document.emulator().unwrap().firmware(),
        None,
    )
    .unwrap()
    .unwrap();
    captured.apply(&mut document).unwrap();
    let sha = sha256_hex(attachment);
    let file = scratch.join(format!("{sha}.wav"));
    fs::write(&file, attachment).unwrap();
    let name = format!("{sha}.wav");
    let document = edited(&document, |v| {
        v["attachments"] = serde_json::json!([{"name": "take", "kind": "audio", "path": format!("attachments/{name}")}]);
    });
    Version {
        document,
        capture: captured,
        attachment: Source::Held(Blob::Attachment(name), file),
    }
}

fn write(location: &Location, version: &Version, scratch: &Path) -> Result<(), String> {
    write_with(&Disk, location, version, scratch)
}

fn write_with(
    writer: &dyn Writer,
    location: &Location,
    version: &Version,
    scratch: &Path,
) -> Result<(), String> {
    persist(
        writer,
        location,
        &version.document,
        &[
            Source::Capture(&version.capture),
            version.attachment_ref(),
            held_base(scratch),
        ],
        &[],
    )
}

impl Version {
    fn attachment_ref(&self) -> Source<'static> {
        match &self.attachment {
            Source::Held(blob, path) => Source::Held(blob.clone(), path.clone()),
            _ => unreachable!(),
        }
    }
}

#[test]
fn persisting_twice_gives_identical_files() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let location = Location::new(dir.path());
    let v = version(scratch.path(), &[1, 2, 3], b"RIFF\x04\0\0\0WAVE");
    write(&location, &v, scratch.path()).unwrap();
    let first = files(dir.path());
    write(&location, &v, scratch.path()).unwrap();
    assert_eq!(files(dir.path()), first);
    assert!(first.contains_key("workspace.json"));
    assert!(first.keys().any(|k| k.starts_with("card/base/")));
    assert!(first.keys().any(|k| k.ends_with(".overlay")));
    assert!(first.keys().any(|k| k.starts_with("attachments/")));
}

/// Counts the writes `persist` makes and refuses the one numbered `stop`, as a crash before it would.
struct Crashing {
    stop: usize,
    calls: Cell<usize>,
}

impl Crashing {
    fn step(&self) -> Result<(), String> {
        let n = self.calls.get();
        self.calls.set(n + 1);
        if n == self.stop {
            return Err("crash".into());
        }
        Ok(())
    }
}

impl Writer for Crashing {
    fn put(&self, blob: &Blob, from: &Path, to: &Path) -> Result<(), String> {
        self.step()?;
        Disk.put(blob, from, to)
    }

    fn commit(&self, root: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.step()?;
        Disk.commit(root, name, bytes)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        self.step()?;
        Disk.remove(path)
    }
}

/// Every blob the document of a location names is in it.
fn complete(location: &Location) -> Document {
    let document = location.read_document().expect("a readable location");
    for blob in document.blobs().unwrap() {
        assert!(
            location.holds(&blob),
            "the document names {blob:?}, which the location lacks"
        );
    }
    document
}

#[test]
fn a_crash_after_any_step_leaves_a_readable_location_that_has_every_blob_its_document_names() {
    let scratch = tempfile::tempdir().unwrap();
    let old = version(scratch.path(), &[1, 2, 3], b"RIFF\x04\0\0\0WAVE");
    let new = version(scratch.path(), &[9, 9], b"RIFF\x08\0\0\0WAVEmore");
    // the old orphans are old enough for the sweep
    let steps = {
        let dir = tempfile::tempdir().unwrap();
        let location = Location::new(dir.path());
        write(&location, &old, scratch.path()).unwrap();
        for entry in files(dir.path()).keys() {
            age(&dir.path().join(entry));
        }
        let counting = Crashing {
            stop: usize::MAX,
            calls: Cell::new(0),
        };
        write_with(&counting, &location, &new, scratch.path()).unwrap();
        counting.calls.get()
    };
    assert!(steps >= 4, "blob, blob, commit and sweeps: {steps}");
    for stop in 0..steps {
        let dir = tempfile::tempdir().unwrap();
        let location = Location::new(dir.path());
        write(&location, &old, scratch.path()).unwrap();
        for entry in files(dir.path()).keys() {
            age(&dir.path().join(entry));
        }
        let crashing = Crashing {
            stop,
            calls: Cell::new(0),
        };
        assert!(write_with(&crashing, &location, &new, scratch.path()).is_err());
        let document = complete(&location);
        let now = document
            .emulator()
            .unwrap()
            .checkpoint()
            .unwrap()
            .to_string();
        let was = old.document.emulator().unwrap().checkpoint().unwrap();
        let is_new = new.document.emulator().unwrap().checkpoint().unwrap();
        assert!(
            now == was || now == is_new,
            "the old version or the new one, step {stop}"
        );
        // run it again: the interrupted persist completes
        write(&location, &new, scratch.path()).unwrap();
        assert_eq!(
            complete(&location).emulator().unwrap().checkpoint(),
            Some(is_new)
        );
    }
}

#[test]
fn the_sweep_keeps_every_named_blob_and_takes_the_rest_but_not_what_is_new_or_a_users_own() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let location = Location::new(dir.path());
    let v = version(scratch.path(), &[1, 2, 3], b"RIFF\x04\0\0\0WAVE");
    write(&location, &v, scratch.path()).unwrap();
    let named = files(dir.path());
    for orphan in [
        "card/aaaa.overlay",
        "card/base/bbbb.img",
        "snapshots/old.snap.gz",
        "snapshots/old.dsp.gz",
        "attachments/stale.wav",
        ".tmpleftover",
    ] {
        fs::create_dir_all(dir.path().join(orphan).parent().unwrap()).unwrap();
        fs::write(dir.path().join(orphan), "x").unwrap();
        age(&dir.path().join(orphan));
    }
    fs::create_dir_all(dir.path().join("dsp/0000")).unwrap();
    fs::write(dir.path().join("dsp/0000/quality.json"), "{}").unwrap();
    age(&dir.path().join("dsp/0000"));
    // written a moment ago: a page may be about to name it
    fs::write(dir.path().join("attachments/fresh.wav"), "x").unwrap();
    // not the layout's: left alone
    fs::write(dir.path().join("notes.txt"), "mine").unwrap();
    write(&location, &v, scratch.path()).unwrap();
    let after = files(dir.path());
    for (name, bytes) in &named {
        assert_eq!(after.get(name), Some(bytes), "{name} is named: kept");
    }
    for gone in [
        "card/aaaa.overlay",
        "card/base/bbbb.img",
        "snapshots/old.snap.gz",
        "attachments/stale.wav",
        ".tmpleftover",
    ] {
        assert!(!after.contains_key(gone), "{gone}");
    }
    assert!(!dir.path().join("dsp/0000").exists());
    assert!(after.contains_key("attachments/fresh.wav") && after.contains_key("notes.txt"));
}

#[test]
fn a_missing_blob_refuses_the_persist_and_commits_nothing() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = fixture();
    let location = Location::new(dir.path());
    let before = files(dir.path());
    let v = version(scratch.path(), &[1], b"RIFF\x04\0\0\0WAVE");
    // the overlay is in the capture, the attachment is not held by anyone
    let refused = persist(
        &Disk,
        &location,
        &v.document,
        &[Source::Capture(&v.capture)],
        &[],
    )
    .unwrap_err();
    assert!(refused.contains("attachments/"), "{refused}");
    assert_eq!(files(dir.path()), before, "not even the overlay is written");
}

#[test]
fn a_document_a_folder_would_not_read_is_refused_and_changes_nothing() {
    let dir = fixture();
    let location = Location::new(dir.path());
    let before = files(dir.path());
    let good = document();
    let mut value = serde_json::to_value(&good).unwrap();
    value["emulator"]["firmware"]["sha256"] = "xyz".into();
    assert!(Document::from_value(value).is_err());
    // an attachment path that leaves the folder cannot be a blob
    let escaping = edited(&good, |v| {
        v["attachments"] = serde_json::json!([{"name": "x", "kind": "audio", "path": "attachments/../workspace.json"}]);
    });
    assert!(persist(&Disk, &location, &escaping, &[], &[]).is_err());
    assert_eq!(files(dir.path()), before);
}

#[test]
fn a_base_from_before_the_hash_names_is_written_under_its_hash_and_the_old_file_goes() {
    let dir = legacy_fixture();
    let location = Location::new(dir.path());
    assert!(
        location.has(&Blob::Base(base_sha())),
        "a mount still finds it"
    );
    assert!(!location.holds(&Blob::Base(base_sha())));
    persist(&Disk, &location, &document(), &[], &[]).unwrap();
    assert!(location.holds(&Blob::Base(base_sha())));
    assert!(!dir.path().join("card/base.img").exists());
    assert_eq!(
        fs::read(dir.path().join(format!("card/base/{}.img", base_sha()))).unwrap(),
        BASE_BYTES
    );
}

#[test]
fn a_backing_location_counts_as_holding_a_blob_without_a_copy() {
    let saved = fixture();
    let working = tempfile::tempdir().unwrap();
    persist(
        &Disk,
        &Location::new(working.path()),
        &document(),
        &[],
        &[&Location::new(saved.path())],
    )
    .unwrap();
    assert!(
        !files(working.path())
            .keys()
            .any(|k| k.starts_with("card/base"))
    );
    // without the backing the same persist is refused
    let other = tempfile::tempdir().unwrap();
    assert!(persist(&Disk, &Location::new(other.path()), &document(), &[], &[]).is_err());
}

#[test]
fn a_folder_with_the_legacy_manifest_opens_and_the_next_persist_moves_it_to_the_new_name() {
    let dir = legacy_fixture();
    fs::rename(
        dir.path().join("workspace.json"),
        dir.path().join("session.json"),
    )
    .unwrap();
    let root = dir.path().canonicalize().unwrap();
    let opened = crate::workspace::bundle::open(&root).unwrap();
    persist(&Disk, &Location::new(&root), &opened.document, &[], &[]).unwrap();
    assert!(!root.join("session.json").exists());
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("workspace.json")).unwrap()).unwrap();
    assert_eq!(saved["schema"], "dk.workspace/3");
    assert_eq!(
        Location::new(&root).read_document().unwrap().id(),
        "fixture"
    );
}
