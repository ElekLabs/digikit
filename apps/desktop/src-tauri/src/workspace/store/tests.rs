use super::*;
use crate::workspace::{
    bundle::{
        open_at,
        tests::{Card, edited, fixture},
    },
    capture::Mode,
    location::Location,
    save::{Save, Target, save},
};
use serde_json::json;
use std::fs;

const TOKEN: &str = "d7fb7f70881d2fc7eff1d3e4313d407d";

/// A saved folder whose document names a running state it does not hold (a migrated `dk.workspace/2` folder).
fn legacy() -> tempfile::TempDir {
    let folder = fixture();
    let location = Location::new(folder.path());
    let doc = edited(&location.read_document().unwrap(), |d| {
        d["emulator"]["resume"] = json!({
            "overlay": null, "token": TOKEN, "main": "0".repeat(64), "core": "0".repeat(64), "savedMs": 1,
        });
    });
    fs::write(location.document_file(), serde_json::to_vec(&doc).unwrap()).unwrap();
    folder
}

/// A store with two entries: one that is not the token's, and the token's.
fn store_with_pair() -> tempfile::TempDir {
    let store = tempfile::tempdir().unwrap();
    for (name, token) in [("a-1", "other"), ("b-2", TOKEN)] {
        let dir = store.path().join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(MARKER), json!({"token": token}).to_string()).unwrap();
        fs::write(dir.join(SNAPSHOT), format!("cf-{token}")).unwrap();
        fs::write(dir.join(SNAPSHOT_DSP), format!("dsp-{token}")).unwrap();
    }
    store
}

fn persist_without_capture(
    folder: &Path,
    store: &Path,
    document: &crate::workspace::document::Document,
) -> Result<(), String> {
    let workspaces = tempfile::tempdir().unwrap();
    let workspaces = workspaces.path().canonicalize().unwrap();
    let input = Save::new(
        folder.into(),
        Target::Folder,
        serde_json::to_value(document).unwrap(),
        Mode::None,
        None,
    )
    .with_store(store.into());
    save(
        &Card::new(&"1".repeat(64), &[]),
        &workspaces,
        &workspaces.join("unsaved"),
        input,
        None,
    )
    .map(drop)
}

fn settle_at(folder: &Path, store: &Path) -> crate::workspace::bundle::OpenWorkspace {
    let location = Location::new(folder);
    let mut opened = open_at(&location).unwrap();
    let places = Places::of(
        &folder.parent().unwrap().join("w"),
        &folder.join("none"),
        folder,
    )
    .unwrap();
    settle(&mut opened, &places, store);
    opened
}

#[test]
fn a_legacy_resume_found_in_the_store_is_copied_into_the_workspace_by_the_next_persist() {
    let folder = legacy();
    let store = store_with_pair();
    let opened = settle_at(folder.path(), store.path());
    assert!(!opened.checkpoint_dropped);
    assert!(opened.document.resume().is_some());
    persist_without_capture(folder.path(), store.path(), &opened.document).unwrap();
    let location = Location::new(folder.path());
    let found = location
        .find(&Blob::Snapshot(TOKEN.into()))
        .expect("the pair is in snapshots/");
    let plain = tempfile::NamedTempFile::new().unwrap();
    gzip::expand(&found[0], plain.path()).unwrap();
    assert_eq!(
        fs::read(plain.path()).unwrap(),
        format!("cf-{TOKEN}").as_bytes()
    );
    gzip::expand(&found[1], plain.path()).unwrap();
    assert_eq!(
        fs::read(plain.path()).unwrap(),
        format!("dsp-{TOKEN}").as_bytes()
    );
    assert!(
        location.read_document().unwrap().resume().is_some(),
        "the document keeps its resume"
    );
    // the store is not needed any more
    persist_without_capture(folder.path(), Path::new("/nonexistent"), &opened.document).unwrap();
}

#[test]
fn a_legacy_resume_found_nowhere_is_dropped_by_the_open_and_the_persist_succeeds() {
    let folder = legacy();
    let store = tempfile::tempdir().unwrap();
    let opened = settle_at(folder.path(), store.path());
    assert!(opened.checkpoint_dropped);
    assert!(opened.document.resume().is_none());
    persist_without_capture(folder.path(), store.path(), &opened.document).unwrap();
    assert!(
        Location::new(folder.path())
            .read_document()
            .unwrap()
            .resume()
            .is_none()
    );
    // without the open's drop the same persist is refused: the open is what keeps it from failing
    let unsettled = legacy();
    let kept = open_at(&Location::new(unsettled.path())).unwrap();
    assert!(persist_without_capture(unsettled.path(), store.path(), &kept.document).is_err());
}
