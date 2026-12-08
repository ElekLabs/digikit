use super::*;
use crate::workspace::bundle::tests::{base_sha, document, edited, fixture};
use crate::workspace::location::Location;
use emmc_card::CardOverlaySector;

fn sector(index: u64, writes: &[(usize, u8)]) -> CardOverlaySector {
    let mut written = [0u8; 64];
    let mut data = [0u8; SECTOR];
    for &(at, byte) in writes {
        written[at / 8] |= 1 << (at % 8);
        data[at] = byte;
    }
    CardOverlaySector {
        sector: index,
        written,
        data,
    }
}

#[test]
fn the_exported_image_is_the_base_with_the_overlay_written_over_it() {
    let dir = tempfile::tempdir().unwrap();
    let base: Vec<u8> = (0..4 * SECTOR).map(|i| (i % 251) as u8).collect();
    let base_file = dir.path().join("base.img");
    fs::write(&base_file, &base).unwrap();
    // one run inside sector 1, two runs in sector 2, and a sector past the end of the base (the image grows)
    let sectors = [
        sector(1, &[(10, 0xaa), (11, 0xbb)]),
        sector(2, &[(0, 1), (511, 2)]),
        sector(6, &[(3, 9)]),
    ];
    let overlay_file = dir.path().join("card.overlay");
    fs::write(&overlay_file, plusdrive_format::encode_overlay(&sectors)).unwrap();

    let out = dir.path().join("out.img");
    // a `.part` left by an earlier crash does not stop the export
    fs::write(dir.path().join("out.img.part"), b"stale bytes from a crash").unwrap();
    export_card(&base_file, Some(&overlay_file), &out).unwrap();

    let mut expected = base.clone();
    expected.resize(7 * SECTOR, 0);
    expected[SECTOR + 10] = 0xaa;
    expected[SECTOR + 11] = 0xbb;
    expected[2 * SECTOR] = 1;
    expected[3 * SECTOR - 1] = 2;
    expected[6 * SECTOR + 3] = 9;
    assert_eq!(fs::read(&out).unwrap(), expected);
    assert!(
        !dir.path().join("out.img.part").exists(),
        "the part file is renamed away"
    );
    // exporting again over the earlier file replaces it whole, with the same bytes
    export_card(&base_file, Some(&overlay_file), &out).unwrap();
    assert_eq!(fs::read(&out).unwrap(), expected);
}

#[test]
fn without_an_overlay_the_image_is_the_base_and_a_failure_leaves_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let base_file = dir.path().join("base.img");
    fs::write(&base_file, vec![7u8; 2 * SECTOR]).unwrap();
    let out = dir.path().join("out.img");
    export_card(&base_file, None, &out).unwrap();
    assert_eq!(fs::read(&out).unwrap(), vec![7u8; 2 * SECTOR]);

    let broken = dir.path().join("broken.overlay");
    fs::write(&broken, [1u8, 2, 3]).unwrap();
    let other = dir.path().join("other.img");
    assert!(export_card(&base_file, Some(&broken), &other).is_err());
    assert!(!other.exists());
    assert!(!dir.path().join("other.img.part").exists());
}

#[test]
fn a_saved_card_is_its_base_and_its_checkpoint_overlay_and_one_not_saved_yet_is_found_in_the_working_folder()
 {
    let saved = fixture();
    let state = tempfile::tempdir().unwrap();
    let working = Location::working(state.path(), "fixture").unwrap();
    working.create().unwrap();
    let places = Places {
        saved: Location::new(saved.path()),
        working: working.clone(),
    };
    let sha = "9".repeat(64);
    let with_checkpoint = edited(&document(), |v| {
        v["emulator"]["card"]["checkpoint"] = sha.clone().into();
    });
    let overlay = saved.path().join(format!("card/{sha}.overlay"));
    fs::write(&overlay, b"overlay").unwrap();
    let (base, found) = card_files(&places, &with_checkpoint).unwrap();
    assert_eq!(
        base,
        saved.path().join(format!("card/base/{}.img", base_sha()))
    );
    assert_eq!(found, Some(overlay));
    let (_, none) = card_files(&places, &document()).unwrap();
    assert_eq!(none, None, "no checkpoint, no overlay");

    // a card made since the last Save is in the working folder only
    let fresh = "5".repeat(64);
    let unsaved = edited(&document(), |v| {
        v["emulator"]["card"]["baseSha256"] = fresh.clone().into();
    });
    assert!(card_files(&places, &unsaved).is_err(), "nowhere yet");
    fs::create_dir_all(working.root().join("card/base")).unwrap();
    let held = working.root().join(format!("card/base/{fresh}.img"));
    fs::write(&held, [1u8; SECTOR]).unwrap();
    assert_eq!(card_files(&places, &unsaved).unwrap().0, held);
}
