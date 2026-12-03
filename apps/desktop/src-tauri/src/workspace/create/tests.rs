use super::*;
use crate::workspace::{document::TargetKind, tests::tiny_firmware};
use digi_control::firmware::sha256_hex;
use serde_json::json;

#[test]
fn a_hardware_only_workspace_has_no_card_and_a_folder_cannot_be_made_twice() {
    let parent = tempfile::tempdir().unwrap();
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let root = parent.path().join("Bench");
    let made = create_hardware(&root, " Bench ", &device, "Port").unwrap();
    assert_eq!(made.document.name(), "Bench");
    assert_eq!(made.document.target(), TargetKind::Hardware);
    assert!(made.document.emulator().is_err());
    assert!(!made.root.join("card").exists());
    assert!(made.root.join("workspace.json").is_file());
    assert!(create_hardware(&root, "", &device, "Port").is_err());
    assert!(create_hardware(&parent.path().join("Other"), "", "no-such-device", "Port").is_err());
    assert!(create_hardware(&parent.path().join("Third"), "", &device, " ").is_err());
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
    let input: Create = serde_json::from_value(json!({
        "destination": dir.path().join("New"), "name": "New", "firmware": firmware,
        "source": "image", "card": image, "runtime": false, "dsp": false, "restoreCheckpoint": false,
    }))
    .unwrap();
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
    let bad: Create = serde_json::from_value(json!({
        "destination": dir.path().join("Bad"), "name": "", "firmware": firmware,
        "source": "image", "card": image, "runtime": false, "dsp": false,
    }))
    .unwrap();
    assert!(create(&card, bad).is_err());
    assert!(!dir.path().join("Bad").exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
}

#[test]
fn a_new_workspace_from_the_live_card_keeps_the_cards_overlay() {
    let dir = tempfile::tempdir().unwrap();
    let firmware = dir.path().join("firmware.syx");
    let image = dir.path().join("card.img");
    let bytes = tiny_firmware();
    fs::write(&firmware, &bytes).unwrap();
    fs::write(&image, vec![5u8; 512]).unwrap();
    struct Live(crate::workspace::bundle::tests::Card, PathBuf);
    impl WorkingCard for Live {
        fn path(&self) -> Result<PathBuf, String> {
            Ok(self.1.clone())
        }
        fn read(
            &self,
            card: &std::path::Path,
        ) -> Result<crate::workspace::bundle::CardCheckpoint, String> {
            self.0.read(card)
        }
    }
    let live = Live(
        crate::workspace::bundle::tests::Card::new(&sha256_hex(&bytes), &[4, 2]),
        image,
    );
    let input: Create = serde_json::from_value(json!({
        "destination": dir.path().join("Live"), "name": "Live", "firmware": firmware,
        "source": "live", "runtime": false, "dsp": false,
    }))
    .unwrap();
    let made = create(&live, input).unwrap();
    let sha = made
        .document
        .emulator()
        .unwrap()
        .checkpoint()
        .unwrap()
        .to_string();
    assert_eq!(
        fs::read(made.root.join(format!("card/{sha}.overlay"))).unwrap(),
        [4, 2]
    );
}
