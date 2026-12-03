use super::*;
use crate::workspace::{
    bundle::{CardCheckpoint, create_hardware, set_target},
    document::TargetKind,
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

#[test]
fn a_hardware_workspace_gets_an_emulator_and_keeps_its_target_and_port() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tiny_firmware();
    let device = firmware_device(&bytes);
    let made = create_hardware(&dir.path().join("Bench"), "Bench", &device, "Port 1").unwrap();
    let pin = Firmware::new("/fw.syx".into(), sha256_hex(&bytes), true, false);

    let added = add_card(made, pin, Origin::Built, |base| {
        fs::write(base, vec![7u8; 512]).unwrap();
        Ok("a".repeat(64))
    })
    .unwrap();
    let doc = &added.document;
    assert_eq!(doc.target(), TargetKind::Hardware);
    assert_eq!(doc.hardware().unwrap().port(), "Port 1");
    let fw = doc.firmware().unwrap();
    assert_eq!(fw.sha256(), sha256_hex(&bytes));
    assert!(fw.runtime() && !fw.dsp());
    assert_eq!(doc.base_sha256(), Some("a".repeat(64).as_str()));
    assert!(doc.checkpoint().is_none());
    // what was written is what a reader gets, and the emulator can be the target now
    let again = read(&added.root).unwrap();
    assert!(again.document.emulator().unwrap().restore_checkpoint());
    set_target(&added.root, TargetKind::Emulator, None).unwrap();
}

#[test]
fn a_failed_card_build_leaves_no_card_folder_and_no_emulator_section() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tiny_firmware();
    let device = firmware_device(&bytes);
    let made = create_hardware(&dir.path().join("Bench"), "", &device, "Port").unwrap();
    let pin = Firmware::new("/fw.syx".into(), sha256_hex(&bytes), true, true);
    let result = add_card(made, pin, Origin::Built, |_| Err("no space".into()));
    assert_eq!(result.err().as_deref(), Some("no space"));
    let root = dir.path().join("Bench").canonicalize().unwrap();
    assert!(!root.join("card").exists());
    assert!(read(&root).unwrap().document.emulator().is_err());
}

#[test]
fn a_firmware_for_another_device_or_a_missing_one_is_refused_and_leaves_no_card() {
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
    assert!(add_emulator(&NoCard, &wrong.root, firmware.clone(), true, true).is_err());
    assert!(!wrong.root.join("card").exists());
    assert!(read(&wrong.root).unwrap().document.emulator().is_err());

    let right = create_hardware(&dir.path().join("Right"), "", &device, "Port").unwrap();
    let missing = dir.path().join("missing.syx");
    assert!(add_emulator(&NoCard, &right.root, missing, true, true).is_err());
    assert!(!right.root.join("card").exists());
}
