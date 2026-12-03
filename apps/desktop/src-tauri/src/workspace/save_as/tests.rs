use super::*;
use crate::workspace::{
    blob::Blob,
    bundle::tests::{Card, base_sha, document, edited, fixture},
    location::Location,
    save::{Save, Target, save},
};
use serde_json::json;
use std::fs;

/// The page's Save As: the document of the workspace it copies under a new id, with what is not a copy's own dropped.
fn fork(doc: &Document, name: &str) -> Document {
    edited(doc, |v| {
        v["id"] = "copy".into();
        v["name"] = name.into();
        v["attachments"] = json!([]);
        v["emulator"].as_object_mut().unwrap().remove("resume");
    })
}

fn app() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn a_save_as_to_a_new_folder_takes_the_base_and_the_card_from_the_old_folder() {
    let app = app();
    let (workspaces, slot) = (
        app.path().canonicalize().unwrap(),
        app.path().join("unsaved"),
    );
    let old = fixture();
    // the old folder has a checkpoint
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    save(
        &card,
        &workspaces,
        &slot,
        Save::new(
            old.path().into(),
            Target::Folder,
            serde_json::to_value(document()).unwrap(),
            crate::workspace::capture::Mode::Overlay,
            Some("live".into()),
        ),
        None,
    )
    .unwrap();
    layout::write(old.path(), &json!({"version": 1})).unwrap();
    let held = Location::new(old.path()).read_document().unwrap();
    let destination = app.path().join("Copy");
    let written = save_as(
        &card,
        &workspaces,
        &slot,
        SaveAs {
            destination: destination.clone(),
            document: serde_json::to_value(fork(&held, "Copy")).unwrap(),
            capture: Mode::None,
            card: None,
            from: Some(old.path().into()),
            store: None,
        },
    )
    .unwrap();
    let copy = Location::new(written.root());
    let doc = copy.read_document().unwrap();
    assert_eq!((doc.id(), doc.name()), ("copy", "Copy"));
    assert!(doc.attachments().is_empty() && doc.resume().is_none());
    assert_eq!(doc.checkpoint(), held.checkpoint());
    assert!(copy.holds(&Blob::Base(base_sha())));
    assert_eq!(
        layout::read(copy.root()).unwrap(),
        Some(json!({"version": 1}))
    );
    assert!(copy.holds(&Blob::Overlay(doc.checkpoint().unwrap().into())));
    // the folder cannot be made twice, and a refusal leaves no staging folder
    let again = SaveAs {
        destination,
        document: serde_json::to_value(fork(&held, "Copy")).unwrap(),
        capture: Mode::None,
        card: None,
        from: Some(old.path().into()),
        store: None,
    };
    assert!(save_as(&card, &workspaces, &slot, again).is_err());
    let names: Vec<_> = fs::read_dir(app.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["Copy"], "{names:?}");
}

#[test]
fn a_save_as_with_the_live_card_writes_its_overlay_and_pins_the_image() {
    let app = app();
    let (workspaces, slot) = (
        app.path().canonicalize().unwrap(),
        app.path().join("unsaved"),
    );
    let old = fixture();
    let card = Card::new(&"1".repeat(64), &[9, 9]);
    let written = save_as(
        &card,
        &workspaces,
        &slot,
        SaveAs {
            destination: app.path().join("Live"),
            document: serde_json::to_value(fork(&document(), "Live")).unwrap(),
            capture: Mode::Overlay,
            card: Some("live".into()),
            from: Some(old.path().into()),
            store: None,
        },
    )
    .unwrap();
    let doc = Location::new(written.root()).read_document().unwrap();
    assert_eq!(
        doc.emulator().unwrap().firmware().image_sha256(),
        Some("1".repeat(64).as_str())
    );
    let sha = doc.checkpoint().unwrap();
    assert_eq!(
        fs::read(written.root().join(format!("card/{sha}.overlay"))).unwrap(),
        [9, 9]
    );
}

#[test]
fn a_save_as_of_a_hardware_workspace_takes_its_unsaved_attachment_from_the_working_folder() {
    let app = app();
    let (workspaces, slot) = (
        app.path().canonicalize().unwrap(),
        app.path().join("unsaved"),
    );
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let original = crate::workspace::create::create_hardware(
        &app.path().join("Bench"),
        "Bench",
        &device,
        "Port",
    )
    .unwrap();
    let wav = app.path().join("take.wav");
    fs::write(&wav, b"RIFF\x04\0\0\0WAVE").unwrap();
    let working = Location::working(&workspaces, original.document.id()).unwrap();
    working.create().unwrap();
    let entry = crate::workspace::attach::attach(&working, wav, None).unwrap();
    let held = edited(&original.document, |v| {
        v["id"] = "bench-copy".into();
        v["name"] = "Bench Copy".into();
        v["attachments"] = json!([entry]);
        v["dsp"] = json!({"module": "some/fx"});
    });
    let written = save_as(
        &Card::new(&"0".repeat(64), &[]),
        &workspaces,
        &slot,
        SaveAs {
            destination: app.path().join("Copy"),
            document: serde_json::to_value(&held).unwrap(),
            capture: Mode::None,
            card: None,
            from: Some(original.root.clone()),
            store: None,
        },
    )
    .unwrap();
    let doc = Location::new(written.root()).read_document().unwrap();
    assert_eq!(doc.attachments().len(), 1);
    assert!(written.root().join(doc.attachments()[0].path()).is_file());
    assert!(!written.root().join("card").exists());
}
