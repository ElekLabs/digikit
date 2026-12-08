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
use std::{fs, path::Path};

const TOKEN: &str = "d7fb7f70881d2fc7eff1d3e4313d407d";

/// A saved folder whose document names a running state it does not hold.
fn without_its_pair() -> tempfile::TempDir {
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

fn persist_without_capture(
    folder: &Path,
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
    );
    save(
        &Card::new(&"1".repeat(64), &[]),
        &workspaces,
        &workspaces.join("unsaved"),
        input,
        None,
    )
    .map(drop)
}

fn settle_at(folder: &Path) -> crate::workspace::bundle::OpenWorkspace {
    let mut opened = open_at(&Location::new(folder)).unwrap();
    let places = Places::of(
        &folder.parent().unwrap().join("w"),
        &folder.join("none"),
        folder,
    )
    .unwrap();
    settle(&mut opened, &places);
    opened
}

#[test]
fn a_resume_whose_pair_is_nowhere_is_dropped_by_the_open_and_the_persist_succeeds() {
    let folder = without_its_pair();
    let written = fs::read(Location::new(folder.path()).document_file()).unwrap();
    let opened = settle_at(folder.path());
    assert!(opened.checkpoint_dropped);
    assert!(opened.document.resume().is_none());
    assert_eq!(
        fs::read(Location::new(folder.path()).document_file()).unwrap(),
        written,
        "nothing is written on open"
    );
    persist_without_capture(folder.path(), &opened.document).unwrap();
    assert!(
        Location::new(folder.path())
            .read_document()
            .unwrap()
            .resume()
            .is_none()
    );
    // without the open's drop the same persist is refused: the open is what keeps it from failing
    let unsettled = without_its_pair();
    let kept = open_at(&Location::new(unsettled.path())).unwrap();
    assert!(persist_without_capture(unsettled.path(), &kept.document).is_err());
}

#[test]
fn a_resume_whose_pair_is_in_the_folder_is_kept() {
    let folder = without_its_pair();
    let snapshots = folder.path().join("snapshots");
    fs::create_dir_all(&snapshots).unwrap();
    for name in [format!("{TOKEN}.snap.gz"), format!("{TOKEN}.dsp.gz")] {
        fs::write(snapshots.join(name), "x").unwrap();
    }
    let opened = settle_at(folder.path());
    assert!(!opened.checkpoint_dropped);
    assert!(opened.document.resume().is_some());
}
