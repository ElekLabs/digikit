use super::*;
use crate::workspace::bundle::CardCheckpoint;

struct Controller {
    folder: Result<Option<PathBuf>, String>,
}

impl WorkingCard for Controller {
    fn path(&self) -> Result<PathBuf, String> {
        Err("no card".into())
    }

    fn read(&self, _: &Path) -> Result<CardCheckpoint, String> {
        Err("no card".into())
    }

    fn device_folder(&self, _: &str) -> Result<Option<PathBuf>, String> {
        self.folder.clone()
    }
}

#[test]
fn the_slot_card_is_built_from_the_folder_the_controller_chooses_and_a_given_card_wins() {
    let empty = Path::new("/empty");
    let folder = Controller {
        folder: Ok(Some("/plus_drive/dn2".into())),
    };
    assert_eq!(
        card_for(&folder, "dn2", None, empty),
        ("/plus_drive/dn2".into(), Origin::Built)
    );
    // a command-line card is the user's: it is imported, and no folder is asked for
    assert_eq!(
        card_for(&folder, "dn2", Some("/cards/mine.img".into()), empty),
        ("/cards/mine.img".into(), Origin::Imported)
    );
    for folder in [Ok(None), Err("no controller".to_string())] {
        assert_eq!(
            card_for(&Controller { folder }, "dn2", None, empty),
            (empty.into(), Origin::Built)
        );
    }
}

#[test]
fn a_new_slot_replaces_the_old_one_and_a_failed_swap_gives_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let slot = dir.path().join("unsaved");
    let staged = dir.path().join("unsaved.staging");
    fs::create_dir(&slot).unwrap();
    fs::write(slot.join("old"), "old").unwrap();
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("new"), "new").unwrap();
    swap(&staged, &slot).unwrap();
    assert!(slot.join("new").is_file() && !slot.join("old").exists());
    assert!(!staged.exists() && !dir.path().join("unsaved.old").exists());

    assert!(swap(&dir.path().join("missing"), &slot).is_err());
    assert!(slot.join("new").is_file());
}

#[test]
fn a_slot_that_cannot_be_built_leaves_the_old_slot_and_no_staging_folder() {
    let dir = tempfile::tempdir().unwrap();
    let slot = dir.path().join("unsaved");
    fs::create_dir(&slot).unwrap();
    fs::write(slot.join("old"), "old").unwrap();
    let result = create_unsaved(
        &Controller { folder: Ok(None) },
        &slot,
        Unsaved {
            firmware: dir.path().join("no-such-firmware.syx"),
            card: None,
            runtime: true,
            dsp: false,
            restore_checkpoint: None,
            prepared: Default::default(),
            additions: Default::default(),
        },
    );
    assert!(result.is_err());
    assert!(slot.join("old").is_file());
    assert!(!dir.path().join("unsaved.staging").exists());
}

#[test]
fn the_slot_of_a_hardware_workspace_holds_just_the_document_and_a_bad_one_keeps_the_old_slot() {
    let dir = tempfile::tempdir().unwrap();
    let slot = dir.path().join("unsaved");
    fs::create_dir(&slot).unwrap();
    fs::write(slot.join("old"), "old").unwrap();
    assert!(create_unsaved_hardware(&slot, "no-such-device", "Port").is_err());
    assert!(slot.join("old").is_file());
    assert!(!dir.path().join("unsaved.staging").exists());

    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let made = create_unsaved_hardware(&slot, &device, "Port").unwrap();
    assert_eq!(made.root, slot);
    let names: Vec<_> = fs::read_dir(&slot)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["workspace.json"]);
    assert!(made.document.emulator().is_err());
}

#[test]
fn opening_the_slot_creates_an_empty_workspace_once_and_then_gives_the_same_one_back() {
    let dir = tempfile::tempdir().unwrap();
    let slot = dir.path().join("unsaved");
    let first = open_slot(&slot).unwrap();
    assert_eq!(first.root, slot);
    assert!(first.document.is_empty());
    let again = open_slot(&slot).unwrap();
    assert_eq!(again.document.id(), first.document.id());
    assert!(!dir.path().join("unsaved.staging").exists());
}

#[test]
fn a_slot_whose_document_cannot_be_read_is_an_error_and_is_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let slot = dir.path().join("unsaved");
    fs::create_dir(&slot).unwrap();
    fs::write(slot.join("workspace.json"), "{").unwrap();
    assert!(open_slot(&slot).is_err());
    assert_eq!(
        fs::read_to_string(slot.join("workspace.json")).unwrap(),
        "{"
    );
}

#[test]
fn resetting_the_slot_replaces_what_it_held_with_an_empty_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let slot = dir.path().join("unsaved");
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    create_unsaved_hardware(&slot, &device, "Port").unwrap();
    assert!(!open_slot(&slot).unwrap().document.is_empty());
    let fresh = reset_slot(&slot).unwrap();
    assert!(fresh.document.is_empty());
    assert!(open_slot(&slot).unwrap().document.is_empty());
}
