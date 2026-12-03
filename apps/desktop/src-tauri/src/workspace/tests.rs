use super::{
    bundle::{
        OpenWorkspace, open,
        tests::{Card, edited},
    },
    capture::Mode,
    create::create_hardware,
    document::{Document, TargetKind},
    location::Location,
    save::{Save, Target, save},
    save_as::{SaveAs, save_as},
    unsaved::create_unsaved,
};
use digi_control::firmware::sha256_hex;
use serde_json::json;
use std::{fs, path::Path};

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

/// The app's folders for a test, and the page's saves into them.
struct App {
    dir: tempfile::TempDir,
}

impl App {
    fn workspaces(&self) -> std::path::PathBuf {
        self.dir.path().join("state").canonicalize().unwrap()
    }

    fn slot(&self) -> std::path::PathBuf {
        self.workspaces().join("unsaved")
    }

    fn save(&self, card: &Card, root: &Path, target: Target, doc: &Document, mode: Mode) {
        self.save_at(card, Path::new("live"), root, target, doc, mode);
    }

    fn save_at(
        &self,
        card: &Card,
        image: &Path,
        root: &Path,
        target: Target,
        doc: &Document,
        mode: Mode,
    ) {
        let input = Save::new(
            root.into(),
            target,
            serde_json::to_value(doc).unwrap(),
            mode,
            (mode != Mode::None).then(|| image.into()),
        );
        save(card, &self.workspaces(), &self.slot(), input, None).unwrap();
    }
}

/// The page's Save As: the document of the workspace it copies under a new id, with the running state and the attachments dropped.
fn fork(doc: &Document, id: &str, name: &str) -> Document {
    edited(doc, |v| {
        v["id"] = id.into();
        v["name"] = name.into();
        v["attachments"] = json!([]);
        v["emulator"].as_object_mut().unwrap().remove("resume");
    })
}

#[test]
fn a_workspace_keeps_its_fields_attachment_and_card_through_save_as_edit_save_and_open() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("state")).unwrap();
    let app = App { dir };
    let dir = &app.dir;
    let firmware = dir.path().join("firmware.syx");
    let image = dir.path().join("card.img");
    let bytes = tiny_firmware();
    fs::write(&firmware, &bytes).unwrap();
    fs::write(&image, vec![5u8; 1024]).unwrap();
    let fw_sha = sha256_hex(&bytes);
    // the running card of the fake reports the firmware it runs
    let card = Card::new(&fw_sha, &[1, 2, 3]);

    // the unsaved slot
    let unsaved: OpenWorkspace = create_unsaved(
        &card,
        &app.slot(),
        serde_json::from_value(json!({
            "firmware": firmware, "card": image, "runtime": false, "dsp": false,
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(unsaved.document.firmware().unwrap().sha256(), fw_sha);

    // Save As: a new folder with the slot as its original and the running card's state
    let destination = dir.path().join("Lifecycle");
    let written = save_as(
        &card,
        &app.workspaces(),
        &app.slot(),
        SaveAs::new(
            destination.clone(),
            serde_json::to_value(fork(&unsaved.document, "lifecycle", "Lifecycle")).unwrap(),
            Mode::Overlay,
            Some("live".into()),
            Some(unsaved.root.clone()),
        ),
    )
    .unwrap();
    let opened = open(written.root()).unwrap();
    assert_eq!(opened.document.name(), "Lifecycle");
    assert_eq!(opened.document.id(), "lifecycle");

    // edit the document in memory (target, name) and attach a file; nothing reaches the folder until the save, which reads the card again
    let wav = dir.path().join("take.wav");
    let wav_bytes = b"RIFF\x04\0\0\0WAVE";
    fs::write(&wav, wav_bytes).unwrap();
    let working = Location::working(&app.workspaces(), "lifecycle").unwrap();
    working.create().unwrap();
    let entry = super::attach::attach(&working, wav, Some(TargetKind::Hardware)).unwrap();
    assert_eq!(open(&opened.root).unwrap().document.attachments().len(), 0);
    assert!(!opened.root.join("attachments").exists());
    let held = edited(&opened.document, |v| {
        v["target"] = "hardware".into();
        v["hardware"] = json!({"port": "port 1"});
        v["name"] = "Lifecycle 2".into();
        v["attachments"] = json!([entry]);
    });
    let changed = Card::new(&fw_sha, &[9, 9]);
    app.save(&changed, &opened.root, Target::Folder, &held, Mode::Overlay);

    let again = open(&opened.root).unwrap();
    let doc = &again.document;
    assert_eq!(doc.name(), "Lifecycle 2");
    assert_eq!(doc.id(), "lifecycle");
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
    let sha = doc.checkpoint().unwrap().to_string();
    assert_eq!(sha, sha256_hex(&[9, 9]));
    assert_eq!(
        fs::read(again.root.join(format!("card/{sha}.overlay"))).unwrap(),
        [9, 9]
    );
}

#[test]
fn a_saved_workspace_moved_to_another_folder_opens_with_its_document_card_and_pair() {
    use crate::workspace::{
        bundle::tests::{controller_checkpoint, document, fixture},
        mount::mount,
        working::Places,
    };
    use std::{cell::RefCell, rc::Rc};
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("state")).unwrap();
    let app = App { dir };
    let folder = fixture();
    let mount_dir = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let (m, s, id) = (
        mount_dir.path().to_path_buf(),
        store.path().to_path_buf(),
        Rc::new(RefCell::new(String::new())),
    );
    *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(
            &m,
            &s,
            &[1, 2, 3],
            (b"cf-state", b"dsp-state"),
            &id,
        ))
    }));
    app.save_at(
        &card,
        &mount_dir.path().join("card.img"),
        folder.path(),
        Target::Folder,
        &document(),
        Mode::Snapshot,
    );
    let moved = app.dir.path().join("elsewhere");
    fs::rename(folder.path(), &moved).unwrap();
    let opened = open(&moved).unwrap();
    assert_eq!(opened.document.id(), "fixture");
    assert!(opened.recovery.is_none());
    let places = Places::of(&app.workspaces(), &app.slot(), &opened.root).unwrap();
    let mounted = mount(&opened, &places).unwrap();
    assert_eq!(
        fs::read(mounted.dir.path().join("overlay.bin")).unwrap(),
        [1, 2, 3]
    );
    let pair = mounted.pair.unwrap();
    assert_eq!(fs::read(pair.snap).unwrap(), b"cf-state");
    assert_eq!(fs::read(pair.dsp).unwrap(), b"dsp-state");
    // the hardware-only kind of workspace moves as well
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let bench = create_hardware(&app.dir.path().join("Bench"), "Bench", &device, "Port").unwrap();
    fs::rename(&bench.root, app.dir.path().join("Bench2")).unwrap();
    assert!(
        open(&app.dir.path().join("Bench2"))
            .unwrap()
            .document
            .emulator()
            .is_err()
    );
}

#[test]
fn a_save_after_a_card_rebuild_writes_the_new_base_not_the_legacy_one_under_its_hash() {
    use crate::workspace::bundle::tests::{BASE_BYTES, document, legacy_fixture};
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("state")).unwrap();
    let app = App { dir };
    let folder = legacy_fixture();
    let rebuilt = vec![9u8; 512];
    let sha = sha256_hex(&rebuilt);
    // the rebuilt base is a blob of the working folder; the document names it
    let working = Location::working(&app.workspaces(), "fixture").unwrap();
    working.create().unwrap();
    fs::create_dir_all(working.root().join("card/base")).unwrap();
    fs::write(
        working.root().join(format!("card/base/{sha}.img")),
        &rebuilt,
    )
    .unwrap();
    let page = edited(&document(), |v| {
        v["emulator"]["card"]["baseSha256"] = sha.clone().into();
    });
    let card = Card::new(&"0".repeat(64), &[1]);
    app.save(&card, folder.path(), Target::Folder, &page, Mode::None);
    let saved = fs::read(folder.path().join(format!("card/base/{sha}.img"))).unwrap();
    assert_eq!(saved, rebuilt);
    assert_ne!(saved, BASE_BYTES);
}
