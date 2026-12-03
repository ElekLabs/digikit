use super::*;
use crate::workspace::{
    blob::{Blob, Disk},
    bundle::{
        open,
        tests::{BASE_BYTES, Card, base_sha, controller_checkpoint, document, edited, fixture},
    },
    capture::Mode,
    document::Document,
    location::Location,
    persist::persist,
    save::{Save, Target, save},
    source::Source,
};
use digi_control::{cards::RESUME_KEY, controller::card_identity};
use std::{cell::RefCell, fs, time::Duration};

struct App {
    dir: tempfile::TempDir,
}

impl App {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn workspaces(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn places(&self, root: &Path) -> Places {
        Places::of(&self.workspaces(), &self.workspaces().join("unsaved"), root).unwrap()
    }

    /// A Save of the running pair, as the controller left it, into `root`.
    fn save_pair(&self, root: &Path, doc: &Document, pair: (&[u8], &[u8])) {
        let mount = tempfile::tempdir().unwrap();
        let store = tempfile::tempdir().unwrap();
        let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
        let (m, s) = (mount.path().to_path_buf(), store.path().to_path_buf());
        let identity = RefCell::new(String::new());
        let (a, b) = (pair.0.to_vec(), pair.1.to_vec());
        *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
            Ok(controller_checkpoint(
                &m,
                &s,
                &[1, 2, 3],
                (&a, &b),
                &identity,
            ))
        }));
        let input = Save::new(
            root.into(),
            Target::Folder,
            serde_json::to_value(doc).unwrap(),
            Mode::Snapshot,
            Some(mount.path().join("card.img")),
        );
        save(
            &card,
            &self.workspaces(),
            &self.workspaces().join("unsaved"),
            input,
            None,
        )
        .unwrap();
    }
}

#[test]
fn the_mount_returns_the_pair_expanded_to_plain_files_and_names_no_resume_key() {
    let app = App::new();
    let folder = fixture();
    app.save_pair(folder.path(), &document(), (b"cf-state", b"dsp-state"));
    let opened = open(folder.path()).unwrap();
    let mounted = mount(&opened, &app.places(&opened.root)).unwrap();
    let pair = mounted
        .pair
        .expect("the document restores its running state");
    assert_eq!(pair.token, "token-1");
    assert_eq!((pair.main.len(), pair.core.as_str()), (64, "core"));
    assert_eq!(fs::read(&pair.snap).unwrap(), b"cf-state");
    assert_eq!(fs::read(&pair.dsp).unwrap(), b"dsp-state");
    assert!(pair.snap.starts_with(mounted.dir.path()));
    assert!(
        !mounted.dir.path().join(RESUME_KEY).exists(),
        "the controller writes the key when it imports the pair"
    );
    assert_eq!(
        fs::read_to_string(mounted.dir.path().join("overlay.bin"))
            .unwrap()
            .as_bytes(),
        [1, 2, 3]
    );
    assert_eq!(
        fs::read_to_string(mounted.dir.path().join(PRIVATE_CARD_MARKER)).unwrap(),
        "used"
    );
}

#[test]
fn no_pair_is_offered_when_the_document_does_not_restore_or_the_card_moved_on() {
    let app = App::new();
    let folder = fixture();
    app.save_pair(folder.path(), &document(), (b"a", b"b"));
    let saved = open(folder.path()).unwrap();
    let off = OpenWorkspace::new(
        saved.root.clone(),
        edited(&saved.document, |v| {
            v["emulator"]["restoreCheckpoint"] = false.into()
        }),
    );
    assert!(mount(&off, &app.places(&off.root)).unwrap().pair.is_none());
    // an overlay-only save moved the card past the pair: it is not the card's state any more
    let moved = Card::new(&"1".repeat(64), &[4, 5]);
    let input = Save::new(
        saved.root.clone(),
        Target::Folder,
        serde_json::to_value(&saved.document).unwrap(),
        Mode::Overlay,
        Some("live".into()),
    );
    save(
        &moved,
        &app.workspaces(),
        &app.workspaces().join("unsaved"),
        input,
        None,
    )
    .unwrap();
    let after = open(folder.path()).unwrap();
    assert!(
        mount(&after, &app.places(&after.root))
            .unwrap()
            .pair
            .is_none()
    );
}

#[test]
fn the_base_overlay_and_pair_are_found_in_the_working_folder_before_the_saved_one() {
    let app = App::new();
    let folder = fixture();
    let saved = open(folder.path()).unwrap();
    let places = app.places(&saved.root);
    places.working.create().unwrap();
    let card = Card::new(&"1".repeat(64), &[8, 8]);
    let input = Save::new(
        saved.root.clone(),
        Target::Working,
        serde_json::to_value(&saved.document).unwrap(),
        Mode::Overlay,
        Some("live".into()),
    );
    let written = save(
        &card,
        &app.workspaces(),
        &app.workspaces().join("unsaved"),
        input,
        None,
    )
    .unwrap();
    drop(written);
    let working_doc = places.working.read_document().unwrap();
    let held = OpenWorkspace::new(saved.root.clone(), working_doc);
    let mounted = mount(&held, &places).unwrap();
    assert_eq!(
        fs::read(mounted.dir.path().join("overlay.bin")).unwrap(),
        [8, 8]
    );
    assert_eq!(fs::read(&mounted.image).unwrap(), BASE_BYTES);
    // the saved folder alone does not have that overlay
    assert!(
        mount(
            &held,
            &Places {
                saved: places.saved.clone(),
                working: places.saved.clone()
            }
        )
        .is_err()
    );
}

#[test]
fn a_built_legacy_base_mounts_by_the_identity_its_document_names() {
    let app = App::new();
    let legacy = crate::workspace::bundle::tests::built_legacy_fixture();
    let opened = open(legacy.path()).unwrap();
    let mounted = mount(&opened, &app.places(&opened.root)).unwrap();
    assert_eq!(fs::read(&mounted.image).unwrap(), BASE_BYTES);
}

#[test]
fn a_base_from_before_the_hash_names_is_mounted_and_a_mount_without_a_base_is_refused() {
    let app = App::new();
    let legacy = crate::workspace::bundle::tests::legacy_fixture();
    let opened = open(legacy.path()).unwrap();
    assert_eq!(opened.document.base_sha256().unwrap(), base_sha());
    let mounted = mount(&opened, &app.places(&opened.root)).unwrap();
    assert_eq!(fs::read(&mounted.image).unwrap(), BASE_BYTES);
    // nothing was written by the open or the mount
    assert!(legacy.path().join("card/base.img").is_file());
    assert!(!legacy.path().join("card/base").exists());
    let empty = tempfile::tempdir().unwrap();
    persist(
        &Disk,
        &Location::new(empty.path()),
        &edited(&document(), |v| v["name"] = "x".into()),
        &[Source::Held(
            Blob::Base(base_sha()),
            legacy.path().join("card/base.img"),
        )],
        &[],
    )
    .unwrap();
    fs::remove_file(empty.path().join(format!("card/base/{}.img", base_sha()))).unwrap();
    let bare = open(empty.path()).unwrap();
    assert!(mount(&bare, &app.places(&bare.root)).is_err());
}

#[test]
fn the_mount_key_is_the_content_of_the_card_not_the_place_or_time_of_the_mount() {
    let app = App::new();
    let folder = fixture();
    let workspace = open(folder.path()).unwrap();
    let places = app.places(&workspace.root);
    let first = mount(&workspace, &places).unwrap();
    // a later mount sees the base image with another mtime, as after a touch, a copy or a restore
    let later = std::time::SystemTime::now() + Duration::from_secs(7200);
    fs::File::options()
        .write(true)
        .open(folder.path().join(format!("card/base/{}.img", base_sha())))
        .unwrap()
        .set_modified(later)
        .unwrap();
    let second = mount(&workspace, &places).unwrap();
    assert_ne!(first.dir.path(), second.dir.path());
    assert_eq!(
        card_identity(&first.image).unwrap(),
        card_identity(&second.image).unwrap(),
        "the controller keys both mounts as one card"
    );
    assert!(
        fs::read_to_string(first.dir.path().join("card.key"))
            .unwrap()
            .ends_with(&base_sha()),
        "the key names the base image by its hash"
    );
}

#[test]
fn a_hardware_only_workspace_has_no_card_to_mount() {
    let app = App::new();
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let parent = tempfile::tempdir().unwrap();
    let made = crate::workspace::create::create_hardware(
        &parent.path().join("Bench"),
        "",
        &device,
        "Port",
    )
    .unwrap();
    assert!(mount(&made, &app.places(&made.root)).is_err());
}
