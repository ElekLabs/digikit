use super::*;
use crate::workspace::tests::tiny_firmware;
use digi_control::firmware::sha256_hex;

/// A firmware file, a working folder and an image of two sectors.
struct Rig {
    _dir: tempfile::TempDir,
    firmware: PathBuf,
    into: Location,
    image: PathBuf,
    bytes: Vec<u8>,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let firmware = dir.path().join("fw.syx");
    fs::write(&firmware, tiny_firmware()).unwrap();
    let bytes: Vec<u8> = (0..1024).map(|i| (i % 250 + 1) as u8).collect();
    let image = dir.path().join("card.img");
    fs::write(&image, &bytes).unwrap();
    let into = Location::new(dir.path().join("working"));
    Rig {
        _dir: dir,
        firmware,
        into,
        image,
        bytes,
    }
}

fn replace(rig: &Rig, input: &Path) -> Result<Emulator, String> {
    replace_card(
        &rig.into,
        rig.firmware.clone(),
        true,
        false,
        Replacement::Image,
        input,
    )
}

fn folder(rig: &Rig) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(rig.into.root().join("card/base"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn an_image_becomes_the_base_blob_and_the_document_names_its_hash_and_the_same_image_again_is_the_same_blob()
 {
    let rig = rig();
    let hash = sha256_hex(&rig.bytes);
    let emulator = replace(&rig, &rig.image).unwrap();
    assert_eq!(emulator.base_sha256(), Some(hash.as_str()));
    assert!(emulator.checkpoint().is_none());
    let blob = rig.into.root().join(format!("card/base/{hash}.img"));
    assert_eq!(fs::read(&blob).unwrap(), rig.bytes);
    let again = replace(&rig, &rig.image).unwrap();
    assert_eq!(again.base_sha256(), Some(hash.as_str()));
    assert_eq!(
        folder(&rig),
        [format!("{hash}.img")],
        "one blob, no temporary file"
    );
    assert_eq!(fs::read(&blob).unwrap(), rig.bytes);
}

#[test]
fn a_missing_or_unusable_image_leaves_the_folder_as_it_was() {
    let rig = rig();
    replace(&rig, &rig.image).unwrap();
    let before = folder(&rig);
    let torn = rig.image.with_file_name("torn.img");
    fs::write(&torn, [1u8; 100]).unwrap();
    let empty = rig.image.with_file_name("empty.img");
    fs::write(&empty, []).unwrap();
    for input in [rig.image.with_file_name("missing.img"), torn, empty] {
        assert!(replace(&rig, &input).is_err(), "{input:?}");
        assert_eq!(folder(&rig), before, "{input:?}");
    }
}
