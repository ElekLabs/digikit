use super::*;
use crate::workspace::document::MANIFEST;
use crate::workspace::resume::{Deadline, QUIT_PATIENCE, SAVE_PATIENCE};
use digi_control::controller::card_identity;
use std::time::Duration;

pub(in crate::workspace) struct Card {
    image: String,
    bytes: Vec<u8>,
    /// What a checkpoint does here (none: the default, declining as a runtime with no pair does), and how often it was asked.
    pub(super) checkpoint:
        std::cell::RefCell<Option<Box<dyn Fn(&Path) -> Result<ResumePoint, Declined>>>>,
    asked: std::cell::Cell<usize>,
}

impl Card {
    pub(in crate::workspace) fn new(image: &str, bytes: &[u8]) -> Self {
        Self {
            image: image.into(),
            bytes: bytes.to_vec(),
            checkpoint: Default::default(),
            asked: Default::default(),
        }
    }
}

impl WorkingCard for Card {
    fn path(&self) -> Result<PathBuf, String> {
        Err("no default card".into())
    }

    fn read(&self, _: &Path) -> Result<CardCheckpoint, String> {
        Ok(CardCheckpoint::new(
            self.bytes.clone(),
            self.image.clone(),
            "0".repeat(64),
            true,
        ))
    }

    fn checkpoint(&self, card: &Path, _: &Deadline) -> Result<ResumePoint, Declined> {
        self.asked.set(self.asked.get() + 1);
        match &*self.checkpoint.borrow() {
            Some(make) => make(card),
            None => Err(Declined::Unsupported),
        }
    }
}

/// The page's edit of a document: its JSON changed by `change`, read back by the rules of a document read from a folder.
pub(in crate::workspace) fn edited(doc: &Document, change: impl FnOnce(&mut Value)) -> Document {
    let mut value = serde_json::to_value(doc).unwrap();
    change(&mut value);
    Document::from_value(value).unwrap()
}

pub(in crate::workspace) fn fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("card")).unwrap();
    fs::write(dir.path().join(BASE), vec![7; 512]).unwrap();
    let fw = Firmware::new("/missing/firmware.syx".into(), "0".repeat(64), true, false);
    Document::new(
        "fixture".into(),
        "Untitled Workspace".into(),
        "fixture".into(),
        fw,
        Origin::Built,
    )
    .publish(dir.path())
    .unwrap();
    dir
}

#[test]
fn checkpoint_mount_is_disposable_and_failed_save_keeps_previous_manifest() {
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let workspace = save(&card, folder.path(), Some(Path::new("live")), "Example").unwrap();
    let first = workspace.document.checkpoint().map(str::to_string).unwrap();
    let (mount_dir, working_image) = mount(&open(&workspace.root).unwrap()).unwrap();
    assert_eq!(fs::read(&working_image).unwrap(), vec![7; 512]);
    assert_eq!(
        fs::read(mount_dir.path().join("overlay.bin")).unwrap(),
        card.bytes
    );
    fs::write(mount_dir.path().join("overlay.bin"), [42]).unwrap();
    assert_eq!(
        fs::read(
            workspace
                .document
                .overlay(&workspace.root)
                .unwrap()
                .unwrap()
        )
        .unwrap(),
        card.bytes,
    );
    let changed = Card::new(&"2".repeat(64), &[42]);
    assert!(save(&changed, folder.path(), Some(&working_image), "Wrong").is_err());
    let again = read(folder.path()).unwrap();
    assert_eq!(again.document.name(), "Example");
    assert_eq!(again.document.checkpoint(), Some(first.as_str()));
}

#[test]
fn dsp_report_survives_a_move_and_failed_copies_keep_the_last_save() {
    use crate::workspace::{document::MANIFEST, dsp};
    use serde_json::json;

    let origin = fixture();
    let card = Card::new(&"1".repeat(64), &[1]);
    let workspace = save(&card, origin.path(), Some(Path::new("live")), "Example").unwrap();
    let checkpoint = workspace.document.checkpoint();
    let selection = edited(&workspace.document, |v| {
        v["dsp"] = json!({"module": "some/fx"});
    });
    let selected = save_document(&card, origin.path(), selection, None, None).unwrap();
    assert_eq!(selected.document.dsp().unwrap().module, "some/fx");
    assert_eq!(selected.document.checkpoint(), checkpoint);
    let source = tempfile::tempdir().unwrap();
    fs::create_dir(source.path().join("quality-media")).unwrap();
    let media = [
        ("comparison", "json", &b"{}"[..]),
        ("audio", "wav", &b"RIFF"[..]),
        ("plot", "png", &b"PNG"[..]),
    ]
    .map(|(name, ext, bytes)| {
        let relative = format!("quality-media/{name}-{}.{ext}", sha256_hex(bytes));
        fs::write(source.path().join(&relative), bytes).unwrap();
        (relative, bytes)
    });
    let unreferenced = format!("quality-media/audio-{}.wav", "0".repeat(64));
    fs::write(source.path().join(&unreferenced), b"unreferenced").unwrap();
    let report = json!({
        "schema": "dk.module-quality/1",
        "module": "some/fx",
        "scope": "declarative SHARC rig checks",
        "sampleRate": 48000,
        "outcome": "fail",
        "diagnostics": [],
        "files": [],
        "comparisons": [{
            "file": media[0].0,
            "baseline": { "file": "outside.wav", "wav": media[1].0 },
            "candidate": { "file": "../../outside.wav", "wav": "../../outside.wav" },
            "plots": [media[2].0]
        }]
    });
    let report_bytes = serde_json::to_vec_pretty(&report).unwrap();
    let report_file = source.path().join("quality.json");
    fs::write(&report_file, &report_bytes).unwrap();
    let report_source = || dsp::ReportSource {
        folder: source.path().to_owned(),
        sha256: sha256_hex(&report_bytes),
    };
    let report_folder = dsp::copy(origin.path(), "some/fx", &report_source()).unwrap();
    assert_eq!(report_folder, format!("dsp/{}", sha256_hex(&report_bytes)));
    // the copy writes no document: the folder name goes in with the next save
    assert_eq!(
        read(origin.path())
            .unwrap()
            .document
            .dsp()
            .unwrap()
            .report_folder,
        None
    );
    let with_report = edited(&selected.document, |v| {
        v["dsp"]["reportFolder"] = json!(report_folder);
    });
    save_document(&card, origin.path(), with_report, None, None).unwrap();

    let manifest = fs::read(origin.path().join(MANIFEST)).unwrap();
    assert!(dsp::copy(origin.path(), "another/fx", &report_source()).is_err());
    let mut replacement = report;
    replacement["outcome"] = json!("pass");
    fs::write(&report_file, serde_json::to_vec(&replacement).unwrap()).unwrap();
    let replaced = dsp::copy(origin.path(), "some/fx", &report_source())
        .err()
        .expect("stale report must be rejected");
    assert!(replaced.contains("changed since it was opened"));
    assert_eq!(fs::read(origin.path().join(MANIFEST)).unwrap(), manifest);
    fs::write(report_file, &report_bytes).unwrap();
    fs::write(source.path().join(&media[1].0), b"changed").unwrap();
    assert!(dsp::copy(origin.path(), "some/fx", &report_source()).is_err());
    #[cfg(unix)]
    {
        let path = source.path().join(&media[1].0);
        let external = tempfile::NamedTempFile::new().unwrap();
        fs::write(external.path(), media[1].1).unwrap();
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(external.path(), path).unwrap();
        assert!(dsp::copy(origin.path(), "some/fx", &report_source()).is_err());
    }
    assert_eq!(fs::read(origin.path().join(MANIFEST)).unwrap(), manifest);
    drop(source);
    let dest = tempfile::tempdir().unwrap();
    let moved = dest.path().join("moved");
    fs::rename(origin.path(), &moved).unwrap();
    let reopened = read(&moved).unwrap();
    assert_eq!(reopened.document.checkpoint(), checkpoint);
    assert_eq!(
        reopened.document.dsp().unwrap().report_folder.as_deref(),
        Some(report_folder.as_str())
    );
    let bundle = moved.join(report_folder);
    assert_eq!(fs::read(bundle.join("quality.json")).unwrap(), report_bytes);
    for (relative, bytes) in media {
        assert_eq!(fs::read(bundle.join(relative)).unwrap(), bytes);
    }
    assert!(!bundle.join(unreferenced).exists());
}

#[test]
fn fork_keeps_base_and_checkpoint_but_does_not_copy_old_results() {
    use crate::workspace::dsp;

    let original_dir = fixture();
    open(original_dir.path()).unwrap();
    let card = Card::new(&"1".repeat(64), &[1]);
    let original = save(
        &card,
        original_dir.path(),
        Some(Path::new("live")),
        "Recorded",
    )
    .unwrap();
    let output = tempfile::tempdir().unwrap();
    let source = output.path().join("old.profile.json");
    fs::write(
        &source,
        br#"{"schema":"dk.profile/1","run":{"id":"first"}}"#,
    )
    .unwrap();
    let entry = attach(original.root.clone(), source, None).unwrap();
    let report =
        br#"{"schema":"dk.module-quality/1","module":"some/fx","outcome":"pass","comparisons":[]}"#;
    fs::write(output.path().join("quality.json"), report).unwrap();
    let source = dsp::ReportSource {
        folder: output.path().to_owned(),
        sha256: sha256_hex(report),
    };
    let report_folder = dsp::copy(&original.root, "some/fx", &source).unwrap();
    let held = edited(&original.document, |v| {
        v["attachments"] = serde_json::json!([entry]);
        v["dsp"] = serde_json::json!({"module": "some/fx", "reportFolder": report_folder});
    });
    let original = save_document(&card, &original.root, held, None, None).unwrap();
    let copy = create(
        &card,
        Create {
            destination: output.path().join("Copy"),
            name: "Recorded Copy".into(),
            firmware: PathBuf::new(),
            source: "live".into(),
            card: None,
            fork: Some(original.root.clone()),
            runtime: false,
            dsp: false,
            restore_checkpoint: None,
            document: None,
            origin: Origin::Imported,
        },
    )
    .unwrap();
    assert_ne!(original.document.id(), copy.document.id());
    assert_eq!(original.document.checkpoint(), copy.document.checkpoint());
    assert_eq!(
        original.document.base_sha256(),
        copy.document.base_sha256(),
        "the copy has the same base image, so the same hash"
    );
    assert!(
        copy.document.resume().is_none(),
        "a copy is another card: nothing resumes on it"
    );
    assert_eq!(original.document.attachments().len(), 1);
    assert!(copy.document.attachments().is_empty());
    assert!(original.document.dsp().unwrap().report_folder.is_some());
    let dsp = copy.document.dsp().unwrap();
    assert_eq!(dsp.module, "some/fx");
    assert!(dsp.report_folder.is_none());
    assert!(!copy.root.join("dsp").exists());
    let next = Card::new(&card.image, &[2]);
    let copy = save(&next, &copy.root, Some(Path::new("live")), "Copy").unwrap();
    assert_ne!(
        read(&original.root).unwrap().document.checkpoint(),
        copy.document.checkpoint()
    );
}

#[test]
fn offline_workspace_accepts_a_legacy_capture_and_rejects_an_escaping_asset() {
    let folder = fixture();
    let foreign = tempfile::tempdir().unwrap();
    let source = foreign.path().join("legacy.profile.json");
    let data = br#"{"schema":"dk.calcaptures/1","cases":[]}"#;
    fs::write(&source, data).unwrap();
    let capture = attach(folder.path().into(), source, None).unwrap();
    assert_eq!(capture.kind(), "capture");
    let root = folder.path().canonicalize().unwrap();
    assert_eq!(
        fs::read(asset(&root, capture.path()).unwrap()).unwrap(),
        data
    );
    assert!(asset(&root, "../workspace.json").is_err());
    // the document is the page's: the copy does not write it
    assert!(read(&root).unwrap().document.attachments().is_empty());
}

#[test]
fn the_digest_of_a_card_names_its_checkpoint() {
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let saved = save(&card, folder.path(), Some(Path::new("live")), "").unwrap();
    assert_eq!(
        saved.document.checkpoint(),
        Some(digest(&card, Path::new("live")).unwrap().as_str())
    );
    let other = Card::new(&"1".repeat(64), &[9]);
    assert_ne!(
        saved.document.checkpoint().unwrap(),
        digest(&other, Path::new("live")).unwrap()
    );
}

#[test]
fn a_saved_switch_to_hardware_and_back_keeps_the_emulator_section_and_its_checkpoint() {
    let folder = fixture();
    let card = Card::new(&"0".repeat(64), &[1, 2, 3]);
    let saved = save(&card, folder.path(), Some(Path::new("live")), "").unwrap();
    let checkpoint = saved.document.checkpoint().map(str::to_string).unwrap();
    let to_hardware = edited(&saved.document, |v| {
        v["target"] = "hardware".into();
        v["hardware"] = serde_json::json!({"port": "Port"});
        v["emulator"]["restoreCheckpoint"] = false.into();
    });
    // a save without the card (the card is not mounted on hardware) keeps the checkpoint as the document names it
    save_document(&card, folder.path(), to_hardware, None, None).unwrap();
    let on_hardware = read(folder.path()).unwrap().document;
    assert_eq!(on_hardware.target(), TargetKind::Hardware);
    assert_eq!(on_hardware.checkpoint(), Some(checkpoint.as_str()));
    assert_eq!(on_hardware.hardware().unwrap().port(), "Port");
    let back = edited(&on_hardware, |v| v["target"] = "emulator".into());
    save_document(&card, folder.path(), back, None, None).unwrap();
    let reread = read(folder.path()).unwrap();
    let back = reread.document;
    assert_eq!(back.target(), TargetKind::Emulator);
    assert_eq!(back.checkpoint(), Some(checkpoint.as_str()));
    assert!(!back.emulator().unwrap().restore_checkpoint());
    assert_eq!(back.hardware().unwrap().port(), "Port");
    assert!(back.overlay(&reread.root).unwrap().is_some());
}

#[test]
fn the_write_refuses_a_document_that_a_folder_would_not_read_and_one_of_another_workspace() {
    let folder = fixture();
    let card = Card::new(&"0".repeat(64), &[]);
    let good = read(folder.path()).unwrap().document;
    let value = |change: fn(&mut Value)| {
        let mut value = serde_json::to_value(&good).unwrap();
        change(&mut value);
        value
    };
    let before = fs::read(folder.path().join(MANIFEST)).unwrap();
    // the active target needs its section; a hash must be a hash; the schema must be ours
    for bad in [
        value(|v| v["target"] = "hardware".into()),
        value(|v| v["emulator"]["firmware"]["sha256"] = "xyz".into()),
        value(|v| v["schema"] = "dk.other/1".into()),
        value(|v| v["id"] = "".into()),
    ] {
        assert!(Document::from_value(bad).is_err());
    }
    // another workspace's document does not replace this folder's
    let other = edited(&good, |v| v["id"] = "another".into());
    assert!(save_document(&card, folder.path(), other, None, None).is_err());
    // a card that is not the document's firmware writes nothing, not even the document
    let wrong = Card::new(&"9".repeat(64), &[1]);
    let renamed = edited(&good, |v| {
        v["name"] = "Renamed".into();
        v["emulator"]["firmware"]["sha256"] = "1".repeat(64).into();
    });
    assert!(
        save_document(
            &wrong,
            folder.path(),
            renamed,
            Some(Path::new("live")),
            None
        )
        .is_err()
    );
    assert_eq!(fs::read(folder.path().join(MANIFEST)).unwrap(), before);
    assert!(fs::read_dir(folder.path().join("card")).unwrap().count() == 1);
}

#[test]
fn the_write_publishes_the_document_by_replacing_the_file_and_leaves_no_temporary_one() {
    let folder = fixture();
    let card = Card::new(&"0".repeat(64), &[1]);
    let good = read(folder.path()).unwrap().document;
    let renamed = edited(&good, |v| v["name"] = "Renamed".into());
    save_document(&card, folder.path(), renamed, None, None).unwrap();
    assert_eq!(read(folder.path()).unwrap().document.name(), "Renamed");
    let names: Vec<_> = fs::read_dir(folder.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}"); // card, workspace.json
}

#[test]
fn a_hardware_only_workspace_has_no_card_and_refuses_emulator_operations() {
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
    assert!(made.root.join(MANIFEST).is_file());
    // the typed refusals: no panic, and nothing written
    assert!(refollow(&made.root).is_err());
    assert!(mount(&made).is_err());
    // the last seen state is kept; a save with no card only renames
    let seen: crate::workspace::document::LastSeen = serde_json::from_value(
        serde_json::json!({"os": "1.0", "imageId": "x", "at": "2026-12-03T10:00:00Z"}),
    )
    .unwrap();
    let with_seen = edited(&made.document, |v| {
        v["hardware"]["lastSeen"] = serde_json::to_value(&seen).unwrap();
    });
    let saved = save_document(
        &Card::new(&"0".repeat(64), &[]),
        &made.root,
        edited(&with_seen, |v| v["name"] = "Renamed".into()),
        None,
        None,
    )
    .unwrap();
    assert_eq!(saved.document.name(), "Renamed");
    assert_eq!(saved.document.hardware().unwrap().last_seen(), Some(&seen));
    assert!(
        save(
            &Card::new(&"0".repeat(64), &[]),
            &made.root,
            Some(Path::new("live")),
            ""
        )
        .is_err()
    );
    // the folder cannot be made twice
    assert!(create_hardware(&root, "", &device, "Port").is_err());
    assert!(create_hardware(&parent.path().join("Other"), "", "no-such-device", "Port").is_err());
}

/// The controller's side of a checkpoint, as far as the card goes: the merged overlay, the marker and the token written beside the
/// image in the mount, and the identity the controller keys the saved state by.
pub(super) fn controller_checkpoint(
    mount: &Path,
    overlay: &[u8],
    identity: &std::cell::RefCell<String>,
) -> ResumePoint {
    let card = mount.join("card.img");
    fs::write(overlay_path(&card), overlay).unwrap();
    fs::write(mount.join(PRIVATE_CARD_MARKER), "used").unwrap();
    fs::write(mount.join(RESUME_KEY), "token-1").unwrap();
    *identity.borrow_mut() = card_identity(&card).unwrap();
    ResumePoint {
        token: "token-1".into(),
        main: "m".repeat(64),
        core: "core".into(),
    }
}

#[test]
fn the_mount_key_is_the_content_of_the_card_not_the_place_or_time_of_the_mount() {
    let folder = fixture();
    let workspace = open(folder.path()).unwrap();
    let (first, first_card) = mount(&workspace).unwrap();
    // a later mount sees the base image with another mtime, as after a touch, a copy or a restore
    let later = std::time::SystemTime::now() + Duration::from_secs(7200);
    fs::File::options()
        .write(true)
        .open(folder.path().join(BASE))
        .unwrap()
        .set_modified(later)
        .unwrap();
    let (second, second_card) = mount(&workspace).unwrap();
    assert_ne!(first.path(), second.path());
    assert_eq!(
        card_identity(&first_card).unwrap(),
        card_identity(&second_card).unwrap(),
        "the controller keys both mounts as one card"
    );
    assert!(
        fs::read_to_string(first.path().join("card.key"))
            .unwrap()
            .ends_with(workspace.document.base_sha256().unwrap()),
        "the key names the base image by its hash"
    );
}

#[test]
fn a_workspace_without_a_base_hash_gets_it_when_opened_and_keeps_it() {
    let folder = fixture();
    let manifest = fs::read_to_string(folder.path().join(MANIFEST)).unwrap();
    assert!(
        !manifest.contains("baseSha256"),
        "the fixture is a document from before the field"
    );
    let opened = open(folder.path()).unwrap();
    let sha = opened.document.base_sha256().map(str::to_string).unwrap();
    assert_eq!(sha, sha256_hex(&[7; 512]));
    assert!(
        fs::read_to_string(folder.path().join(MANIFEST))
            .unwrap()
            .contains(&sha)
    );
}

#[test]
fn only_a_save_that_asks_for_a_checkpoint_asks_the_runtime_and_the_unsupported_ones_save_the_card_alone()
 {
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let plain = save(&card, folder.path(), Some(Path::new("live")), "").unwrap();
    assert_eq!(card.asked.get(), 0, "an autosave never asks");
    assert!(plain.document.resume().is_none());
    // a runtime that cannot be checkpointed (stock, no DSP session): the save is the overlay alone, with nothing said
    let unsupported = save_resumable(
        &card,
        folder.path(),
        Some(Path::new("live")),
        "",
        Some(SAVE_PATIENCE),
    )
    .unwrap();
    assert_eq!(card.asked.get(), 1);
    assert!(unsupported.document.resume().is_none());
    assert_eq!(
        unsupported.document.checkpoint(),
        plain.document.checkpoint()
    );
}

#[test]
fn a_checkpoint_that_fails_or_times_out_saves_the_overlay_alone_and_keeps_an_earlier_one_for_the_card_it_matches()
 {
    let folder = fixture();
    let identity = std::cell::RefCell::new(String::new());
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let workspace = open(folder.path()).unwrap();
    let (mount_dir, image) = mount(&workspace).unwrap();
    let mount_path = mount_dir.path().to_path_buf();
    *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(&mount_path, &[1, 2, 3], &identity))
    }));
    let first =
        save_resumable(&card, folder.path(), Some(&image), "", Some(SAVE_PATIENCE)).unwrap();
    assert!(first.document.live_resume().is_some());
    *card.checkpoint.borrow_mut() = Some(Box::new(|_| {
        Err(Declined::Failed(
            "checkpoint did not finish within 5 s".into(),
        ))
    }));
    // the same card: the overlay is what the checkpoint saved, so the earlier checkpoint still holds
    let same = save_resumable(&card, folder.path(), Some(&image), "", Some(SAVE_PATIENCE)).unwrap();
    assert!(same.document.live_resume().is_some());
    // the card moved on: the overlay is saved, and the old checkpoint no longer belongs to it
    let moved = Card::new(&"1".repeat(64), &[4, 5, 6]);
    *moved.checkpoint.borrow_mut() = Some(Box::new(|_| Err(Declined::Failed("timed out".into()))));
    let after =
        save_resumable(&moved, folder.path(), Some(&image), "", Some(QUIT_PATIENCE)).unwrap();
    assert_eq!(
        fs::read(after.document.overlay(&after.root).unwrap().unwrap()).unwrap(),
        [4, 5, 6]
    );
    assert!(after.document.resume().is_some() && after.document.live_resume().is_none());
}

#[test]
fn the_saved_overlay_is_the_one_the_checkpoint_wrote_so_a_remount_has_the_checkpoints_identity() {
    let folder = fixture();
    let workspace = open(folder.path()).unwrap();
    let (mount_dir, image) = mount(&workspace).unwrap();
    assert_eq!(
        fs::read_to_string(mount_dir.path().join(PRIVATE_CARD_MARKER)).unwrap(),
        "fresh"
    );
    let identity = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    // what the runtime would dump (`card.overlay`) differs from the file the checkpoint wrote: the file wins
    let card = Card::new(&"1".repeat(64), &[9, 9]);
    let (mount_path, at_checkpoint) = (mount_dir.path().to_path_buf(), identity.clone());
    *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(
            &mount_path,
            &[1, 2, 3],
            &at_checkpoint,
        ))
    }));
    let saved =
        save_resumable(&card, folder.path(), Some(&image), "", Some(SAVE_PATIENCE)).unwrap();
    assert_eq!(
        fs::read(saved.document.overlay(&saved.root).unwrap().unwrap()).unwrap(),
        [1, 2, 3]
    );
    let again = open(folder.path()).unwrap();
    let (remounted, remounted_card) = mount(&again).unwrap();
    assert_ne!(remounted.path(), mount_dir.path());
    assert_eq!(
        card_identity(&remounted_card).unwrap(),
        *identity.borrow(),
        "the controller computes the identity the checkpoint was published under"
    );
    // an overlay-only save after it drops the token from the card: nothing resumes a state the card moved past
    let moved = Card::new(&"1".repeat(64), &[7]);
    let after = save(&moved, folder.path(), Some(&image), "").unwrap();
    let (third, _) = mount(&after).unwrap();
    assert!(!third.path().join(RESUME_KEY).exists());
}

#[test]
fn save_as_of_a_hardware_workspace_copies_its_document_attachments_and_dsp_selection() {
    let parent = tempfile::tempdir().unwrap();
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let original = create_hardware(&parent.path().join("Bench"), "Bench", &device, "Port").unwrap();
    let seen: crate::workspace::document::LastSeen = serde_json::from_value(
        serde_json::json!({"os": "1.0", "imageId": "x", "at": "2026-12-03T10:00:00Z"}),
    )
    .unwrap();
    let wav = parent.path().join("take.wav");
    fs::write(&wav, b"RIFF\x04\0\0\0WAVE").unwrap();
    let entry = attach(original.root.clone(), wav, Some(TargetKind::Hardware)).unwrap();
    let held = edited(&original.document, |v| {
        v["hardware"]["lastSeen"] = serde_json::to_value(&seen).unwrap();
        v["attachments"] = serde_json::json!([entry]);
        v["dsp"] = serde_json::json!({"module": "some/fx"});
    });

    let copy = create(
        &Card::new(&"0".repeat(64), &[]),
        Create {
            destination: parent.path().join("Copy"),
            name: "Bench Copy".into(),
            firmware: PathBuf::new(),
            source: "live".into(),
            card: None,
            fork: Some(original.root.clone()),
            runtime: false,
            dsp: false,
            restore_checkpoint: None,
            // the original as the page holds it: its edits are not saved in the folder
            document: Some(serde_json::to_value(&held).unwrap()),
            origin: Origin::Imported,
        },
    )
    .unwrap();
    let doc = &copy.document;
    assert_ne!(doc.id(), original.document.id());
    assert_eq!(doc.name(), "Bench Copy");
    assert!(doc.emulator().is_err() && !copy.root.join("card").exists());
    assert_eq!(doc.target(), TargetKind::Hardware);
    assert_eq!(doc.hardware().unwrap().last_seen(), Some(&seen));
    assert_eq!(doc.dsp().unwrap().module, "some/fx");
    assert_eq!(doc.attachments().len(), 1);
    assert!(copy.root.join(doc.attachments()[0].path()).is_file());
    // the folder reads back as written
    assert_eq!(read(&copy.root).unwrap().document.id(), doc.id());
}
