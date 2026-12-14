use super::*;
use crate::workspace::{
    document::{Origin, TargetKind},
    tests::tiny_firmware,
};
use digi_control::firmware::sha256_hex;

#[test]
fn a_hardware_only_workspace_has_no_card_and_a_folder_cannot_be_made_twice() {
    let parent = tempfile::tempdir().unwrap();
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let root = parent.path().join("Bench");
    let made = create_hardware(&root, " Bench ", &device, "Port").unwrap();
    assert_eq!(made.document.name(), "Bench");
    assert_eq!(made.document.target(), Some(TargetKind::Hardware));
    assert!(made.document.emulator().is_err());
    assert!(!made.root.join("card").exists());
    assert!(made.root.join("workspace.json").is_file());
    assert!(create_hardware(&root, "", &device, "Port").is_err());
    assert!(create_hardware(&parent.path().join("Other"), "", "no-such-device", "Port").is_err());
    assert!(create_hardware(&parent.path().join("Third"), "", &device, " ").is_err());
}

#[test]
fn an_empty_workspace_has_a_name_and_no_device_no_target_and_no_card() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Empty");
    let made = create_empty(&root, "").unwrap();
    assert_eq!(made.document.name(), "Untitled Workspace");
    assert!(made.document.is_empty());
    assert!(made.document.device().is_none() && made.document.target().is_none());
    assert!(made.document.emulator().is_err());
    assert!(!made.root.join("card").exists());
    let again = Document::open(&made.root).unwrap();
    assert_eq!(again.bytes().unwrap(), made.document.bytes().unwrap());
    assert!(create_empty(&root, "").is_err());
}

#[test]
fn a_target_without_a_device_is_refused() {
    let mut raw = serde_json::json!({
        "schema": "dk.workspace/3", "id": "x", "name": "X",
        "target": "hardware", "hardware": { "port": "Port" }
    });
    assert!(Document::from_value(raw.clone()).is_err());
    raw["device"] = "one".into();
    assert!(Document::from_value(raw).is_ok());
}

#[test]
fn a_new_workspace_from_a_card_image_has_its_base_under_its_hash_and_leaves_nothing_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let firmware = dir.path().join("firmware.syx");
    let image = dir.path().join("card.img");
    let bytes = tiny_firmware();
    fs::write(&firmware, &bytes).unwrap();
    fs::write(&image, vec![5u8; 1024]).unwrap();
    let card = crate::workspace::bundle::tests::Card::new(&sha256_hex(&bytes), &[1]);
    let input = Create::unsaved(
        dir.path().join("New"),
        firmware.clone(),
        image.clone(),
        Origin::Imported,
        false,
        false,
        Some(false),
        Default::default(),
    );
    let made = create(&card, input).unwrap();
    let sha = made
        .document
        .emulator()
        .unwrap()
        .base_sha256()
        .unwrap()
        .to_string();
    assert_eq!(sha, sha256_hex(&vec![5u8; 1024]));
    assert_eq!(
        fs::read(made.root.join(format!("card/base/{sha}.img"))).unwrap(),
        vec![5u8; 1024]
    );
    assert!(!made.document.emulator().unwrap().restore_checkpoint());
    assert!(made.document.emulator().unwrap().checkpoint().is_none());
    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["New", "card.img", "firmware.syx"]);
    // a card that is not a whole number of sectors is refused, with nothing left behind
    fs::write(&image, vec![5u8; 100]).unwrap();
    let bad = Create::unsaved(
        dir.path().join("Bad"),
        firmware,
        image,
        Origin::Imported,
        false,
        false,
        None,
        Default::default(),
    );
    assert!(create(&card, bad).is_err());
    assert!(!dir.path().join("Bad").exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
}
