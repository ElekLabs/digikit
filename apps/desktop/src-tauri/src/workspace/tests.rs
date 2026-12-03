use super::{
    bundle::{
        attach, create, digest, open, save_document,
        tests::{Card, edited},
    },
    document::TargetKind,
    unsaved::create_unsaved,
};
use digi_control::firmware::sha256_hex;
use serde_json::json;
use std::{fs, path::Path};

use super::document::Document;

/// A firmware image as small as the device check accepts: one SysEx message with a known device byte. `create_unsaved` identifies it
/// but does not run it.
pub(super) fn tiny_firmware() -> Vec<u8> {
    let registry = device_profile::Registry::load().unwrap();
    let info = patchkit::devdata::all()
        .iter()
        .find(|d| {
            patchkit::syx::Device::from_id(d.syx_id).is_ok()
                && registry
                    .devices()
                    .iter()
                    .any(|p| p.short == d.short && p.card.is_some())
        })
        .expect("a device with a card");
    vec![0xf0, 0, 0, 0, info.syx_id, 0xf7]
}

#[test]
fn a_workspace_keeps_its_fields_attachment_and_card_through_save_as_edit_save_and_open() {
    let dir = tempfile::tempdir().unwrap();
    let firmware = dir.path().join("firmware.syx");
    let image = dir.path().join("card.img");
    let bytes = tiny_firmware();
    fs::write(&firmware, &bytes).unwrap();
    fs::write(&image, vec![5u8; 1024]).unwrap();
    let fw_sha = sha256_hex(&bytes);
    // the running card of the fake reports the firmware it runs
    let card = Card::new(&fw_sha, &[1, 2, 3]);

    // the unsaved slot
    let slot = dir.path().join("state").join("unsaved");
    fs::create_dir(slot.parent().unwrap()).unwrap();
    let unsaved = create_unsaved(
        &card,
        &slot,
        serde_json::from_value(json!({
            "firmware": firmware, "card": image, "runtime": false, "dsp": false,
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(unsaved.document.firmware().unwrap().sha256(), fw_sha);

    // Save As: a new folder with the slot as its original and the running card's state
    let destination = dir.path().join("Lifecycle");
    let saved = create(
        &card,
        serde_json::from_value(json!({
            "destination": destination, "name": "Lifecycle", "firmware": "", "source": "live",
            "card": "live", "fork": unsaved.root, "runtime": false, "dsp": false,
        }))
        .unwrap(),
    )
    .unwrap();
    let opened = open(&saved.root).unwrap();
    assert_eq!(opened.document.name(), "Lifecycle");
    assert_eq!(opened.document.id(), saved.document.id());

    // edit the document in memory (target, name) and attach a file; nothing is written until the save, which reads the card again
    let wav = dir.path().join("take.wav");
    let wav_bytes = b"RIFF\x04\0\0\0WAVE";
    fs::write(&wav, wav_bytes).unwrap();
    let entry = attach(opened.root.clone(), wav, Some(TargetKind::Hardware)).unwrap();
    assert_eq!(open(&opened.root).unwrap().document.attachments().len(), 0);
    let held: Document = edited(&opened.document, |v| {
        v["target"] = "hardware".into();
        v["hardware"] = json!({"port": "port 1"});
        v["name"] = "Lifecycle 2".into();
        v["attachments"] = json!([entry]);
    });
    let changed = Card::new(&fw_sha, &[9, 9]);
    save_document(&changed, &opened.root, held, Some(Path::new("live")), None).unwrap();

    let again = open(&opened.root).unwrap();
    let doc = &again.document;
    assert_eq!(doc.name(), "Lifecycle 2");
    assert_eq!(doc.id(), saved.document.id());
    assert_eq!(doc.firmware().unwrap().sha256(), fw_sha);
    assert_eq!(
        doc.firmware().unwrap().path(),
        firmware.canonicalize().unwrap()
    );
    assert_eq!(doc.target(), TargetKind::Hardware);
    assert_eq!(doc.hardware().unwrap().port(), "port 1");
    assert_eq!(doc.attachments().len(), 1);
    assert_eq!(doc.attachments()[0].kind(), "audio");
    assert_eq!(
        fs::read(again.root.join(doc.attachments()[0].path())).unwrap(),
        wav_bytes
    );
    let expected = digest(&changed, Path::new("live")).unwrap();
    assert_eq!(doc.checkpoint(), Some(expected.as_str()));
    assert_ne!(doc.checkpoint(), saved.document.checkpoint());
}
