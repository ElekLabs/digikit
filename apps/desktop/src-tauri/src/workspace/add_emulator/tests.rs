use super::*;
use crate::workspace::{
    bundle::CardCheckpoint,
    create::{create_empty, create_hardware},
    document::{Document, TargetKind},
    tests::tiny_firmware,
};
use digi_control::firmware::sha256_hex;

struct NoCard;

impl WorkingCard for NoCard {
    fn path(&self) -> Result<PathBuf, String> {
        Err("no card".into())
    }

    fn read(&self, _: &Path) -> Result<CardCheckpoint, String> {
        Err("no card".into())
    }
}

/// The device the tiny firmware is for.
fn firmware_device(bytes: &[u8]) -> String {
    digi_control::runtime_patch::device_short(bytes)
        .unwrap()
        .into()
}

fn pin(bytes: &[u8]) -> Firmware {
    Firmware::new("/fw.syx".into(), sha256_hex(bytes), true, false)
}

#[test]
fn a_hardware_workspace_gets_an_emulator_section_and_the_card_is_a_blob_in_the_working_folder() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tiny_firmware();
    let device = firmware_device(&bytes);
    let made = create_hardware(&dir.path().join("Bench"), "Bench", &device, "Port 1").unwrap();
    let working = Location::new(dir.path().join("working"));
    let identity = "a".repeat(64);
    let emulator = add_card(&working, pin(&bytes), Origin::Built, |base| {
        fs::write(base, vec![7u8; 512]).unwrap();
        Ok("a".repeat(64))
    })
    .unwrap();
    let fw = emulator.firmware();
    assert_eq!(fw.sha256(), sha256_hex(&bytes));
    assert!(fw.runtime() && !fw.dsp());
    assert_eq!(emulator.base_sha256(), Some(identity.as_str()));
    assert!(emulator.checkpoint().is_none() && emulator.restore_checkpoint());
    assert_eq!(
        fs::read(working.root().join(format!("card/base/{identity}.img"))).unwrap(),
        vec![7u8; 512]
    );
    // the saved folder and its document are untouched
    assert!(!made.root.join("card").exists());
    let again = made.root.join("workspace.json");
    let doc = Document::open(&made.root).unwrap();
    assert!(again.is_file() && doc.emulator().is_err());
    assert_eq!(doc.target(), Some(TargetKind::Hardware));
    assert_eq!(doc.hardware().unwrap().port(), "Port 1");
    // no temporary file is left in the blob folder
    assert_eq!(
        fs::read_dir(working.root().join("card/base"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn a_second_set_up_keeps_the_first_card_and_adds_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tiny_firmware();
    let working = Location::new(dir.path().join("working"));
    for (fill, id) in [(1u8, "a"), (2u8, "b")] {
        add_card(&working, pin(&bytes), Origin::Built, |base| {
            fs::write(base, vec![fill; 512]).unwrap();
            Ok(id.repeat(64))
        })
        .unwrap();
    }
    assert_eq!(
        fs::read(
            working
                .root()
                .join(format!("card/base/{}.img", "a".repeat(64)))
        )
        .unwrap(),
        vec![1u8; 512]
    );
    assert_eq!(
        fs::read(
            working
                .root()
                .join(format!("card/base/{}.img", "b".repeat(64)))
        )
        .unwrap(),
        vec![2u8; 512]
    );
}

#[test]
fn a_failed_card_build_leaves_no_card_file() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tiny_firmware();
    let working = Location::new(dir.path().join("working"));
    let result = add_card(&working, pin(&bytes), Origin::Built, |_| {
        Err("no space".into())
    });
    assert_eq!(result.err().as_deref(), Some("no space"));
    assert_eq!(
        fs::read_dir(working.root().join("card/base"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn a_firmware_for_another_device_or_a_missing_one_is_refused_and_builds_no_card() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tiny_firmware();
    let firmware = dir.path().join("firmware.syx");
    fs::write(&firmware, &bytes).unwrap();
    let device = firmware_device(&bytes);
    let other = device_profile::Registry::load()
        .unwrap()
        .devices()
        .iter()
        .find(|p| p.short != device)
        .map(|p| p.short.clone())
        .expect("a second device");
    let wrong = create_hardware(&dir.path().join("Other"), "", &other, "Port").unwrap();
    let working = Location::new(dir.path().join("working"));
    let saved = Location::new(&wrong.root);
    assert!(add_emulator(&NoCard, &saved, &working, firmware.clone(), true, true).is_err());
    assert!(!working.exists());

    let right = create_hardware(&dir.path().join("Right"), "", &device, "Port").unwrap();
    let missing = dir.path().join("missing.syx");
    assert!(
        add_emulator(
            &NoCard,
            &Location::new(&right.root),
            &working,
            missing,
            true,
            true
        )
        .is_err()
    );
    assert!(!working.exists());
}

#[test]
fn an_empty_workspace_has_no_device_to_refuse_a_firmware_with_and_one_with_a_device_still_refuses_another()
 {
    let dir = tempfile::tempdir().unwrap();
    let empty = create_empty(&dir.path().join("Empty"), "").unwrap();
    assert!(empty.document.is_empty() && empty.document.device().is_none());
    assert!(check_device(empty.document.device(), "one").is_ok());
    assert!(check_device(Some("one"), "one").is_ok());
    assert!(check_device(Some("two"), "one").is_err());
}
