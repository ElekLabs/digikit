use super::*;
use crate::workspace::{
    bundle::{CardCheckpoint, create_hardware},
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

    let root = made.root.clone();
    let emulator = add_card(made, pin, Origin::Built, |base| {
        fs::write(base, vec![7u8; 512]).unwrap();
        Ok("a".repeat(64))
    })
    .unwrap();
    let fw = emulator.firmware();
    assert_eq!(fw.sha256(), sha256_hex(&bytes));
    assert!(fw.runtime() && !fw.dsp());
    assert_eq!(emulator.base_sha256(), Some("a".repeat(64).as_str()));
    assert!(emulator.checkpoint().is_none());
    assert!(emulator.restore_checkpoint());
    // the card is in the folder, the document is not written: the section reaches the folder with the next save
    assert!(root.join("card/base.img").is_file());
    let again = read(&root).unwrap().document;
    assert!(again.emulator().is_err());
    assert_eq!(again.target(), TargetKind::Hardware);
    assert_eq!(again.hardware().unwrap().port(), "Port 1");
}

#[test]
fn a_card_built_and_not_saved_is_replaced_by_the_next_set_up() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tiny_firmware();
    let device = firmware_device(&bytes);
    let made = create_hardware(&dir.path().join("Bench"), "Bench", &device, "Port").unwrap();
    let pin = || Firmware::new("/fw.syx".into(), sha256_hex(&bytes), true, false);
    let root = made.root.clone();
    add_card(read(&root).unwrap(), pin(), Origin::Built, |base| {
        fs::write(base, vec![1u8; 512]).unwrap();
        Ok("a".repeat(64))
    })
    .unwrap();
    add_card(read(&root).unwrap(), pin(), Origin::Built, |base| {
        fs::write(base, vec![2u8; 512]).unwrap();
        Ok("b".repeat(64))
    })
    .unwrap();
    assert_eq!(
        fs::read(root.join("card/base.img")).unwrap(),
        vec![2u8; 512]
    );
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
