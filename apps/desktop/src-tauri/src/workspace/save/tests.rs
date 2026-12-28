use super::*;
use crate::workspace::{
    blob::Blob,
    bundle::{
        WorkingCard,
        tests::{Card, base_sha, controller_checkpoint, document, edited, fixture},
    },
    location::Location,
    resume::{Declined, Monotonic, QUIT_PATIENCE},
};
use digi_control::{cards::RESUME_KEY, firmware::sha256_hex};
use serde_json::json;
use std::{cell::RefCell, fs, path::Path, rc::Rc};

/// The app's workspaces folder, with a place for the unsaved slot in it.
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

    fn slot(&self) -> PathBuf {
        self.workspaces().join("unsaved")
    }

    fn save(
        &self,
        card: &impl WorkingCard,
        root: &Path,
        target: Target,
        doc: &Document,
        mode: Mode,
        patience: Option<Patience>,
    ) -> Result<Written, String> {
        self.save_at(card, "live".as_ref(), root, target, doc, mode, patience)
    }

    /// The card is the image the controller's checkpoint wrote its overlay beside.
    #[allow(clippy::too_many_arguments)]
    fn save_at(
        &self,
        card: &impl WorkingCard,
        image: &Path,
        root: &Path,
        target: Target,
        doc: &Document,
        mode: Mode,
        patience: Option<Patience>,
    ) -> Result<Written, String> {
        let input = Save::new(
            root.into(),
            target,
            serde_json::to_value(doc).unwrap(),
            mode,
            (mode != Mode::None).then(|| image.into()),
        );
        save(card, &self.workspaces(), &self.slot(), input, patience)
    }
}

fn overlay_of(root: &Path) -> Vec<u8> {
    let doc = Location::new(root).read_document().unwrap();
    let sha = doc.emulator().unwrap().checkpoint().unwrap().to_string();
    fs::read(root.join(format!("card/{sha}.overlay"))).unwrap()
}

#[test]
fn a_save_of_the_overlay_names_the_checkpoint_pins_the_image_and_writes_the_blob() {
    let app = App::new();
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let written = app
        .save(
            &card,
            folder.path(),
            Target::Folder,
            &document(),
            Mode::Overlay,
            None,
        )
        .unwrap();
    assert_eq!(overlay_of(folder.path()), [1, 2, 3]);
    assert_eq!(card.asked.get(), 0, "an autosave never asks the runtime");
    // what the persist answers is the machine fields: the checkpoint, the image the card runs (the pin) and no running state
    let machine = serde_json::to_value(&written).unwrap()["machine"].clone();
    assert_eq!(machine["imageSha256"], "1".repeat(64));
    assert_eq!(machine["checkpoint"], sha256_hex(&[1, 2, 3]));
    assert!(machine.get("resume").is_none());
}

#[test]
fn only_a_snapshot_save_asks_the_runtime_and_an_unsupported_one_saves_the_card_alone() {
    let app = App::new();
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    app.save(
        &card,
        folder.path(),
        Target::Folder,
        &document(),
        Mode::Snapshot,
        None,
    )
    .unwrap();
    assert_eq!(card.asked.get(), 1);
    let doc = Location::new(folder.path()).read_document().unwrap();
    assert!(doc.resume().is_none());
    assert_eq!(overlay_of(folder.path()), [1, 2, 3]);
}

#[test]
fn a_snapshot_save_keeps_the_pair_gzip_in_the_folder_and_the_checkpoints_overlay() {
    let app = App::new();
    let folder = fixture();
    let mount = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let identity = Rc::new(RefCell::new(String::new()));
    let card = Card::new(&"1".repeat(64), &[9, 9]);
    let (m, s, id) = (
        mount.path().to_path_buf(),
        store.path().to_path_buf(),
        identity.clone(),
    );
    // what the runtime would dump differs from the file the checkpoint wrote: the file wins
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
        &mount.path().join("card.img"),
        folder.path(),
        Target::Folder,
        &document(),
        Mode::Snapshot,
        None,
    )
    .unwrap();
    assert_eq!(overlay_of(folder.path()), [1, 2, 3]);
    let doc = Location::new(folder.path()).read_document().unwrap();
    let resume = doc.resume().expect("the pair belongs to the saved overlay");
    assert_eq!(resume.token(), "token-1");
    let location = Location::new(folder.path());
    let found = location.find(&Blob::Snapshot("token-1".into())).unwrap();
    let plain = tempfile::NamedTempFile::new().unwrap();
    crate::workspace::gzip::expand(&found[0], plain.path()).unwrap();
    assert_eq!(fs::read(plain.path()).unwrap(), b"cf-state");
    crate::workspace::gzip::expand(&found[1], plain.path()).unwrap();
    assert_eq!(fs::read(plain.path()).unwrap(), b"dsp-state");
}

#[test]
fn a_failed_checkpoint_saves_the_overlay_alone_and_the_earlier_pair_belongs_to_the_card_it_matches()
{
    let app = App::new();
    let folder = fixture();
    let mount = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let identity = Rc::new(RefCell::new(String::new()));
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    let (m, s, id) = (
        mount.path().to_path_buf(),
        store.path().to_path_buf(),
        identity,
    );
    *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(&m, &s, &[1, 2, 3], (b"a", b"b"), &id))
    }));
    let image = mount.path().join("card.img");
    app.save_at(
        &card,
        &image,
        folder.path(),
        Target::Folder,
        &document(),
        Mode::Snapshot,
        None,
    )
    .unwrap();
    let first = Location::new(folder.path()).read_document().unwrap();
    assert!(first.resume().is_some());
    // the checkpoint fails and the card moved on: the overlay is saved, and the old pair no longer belongs to it, so the document drops it
    let moved = Card::new(&"1".repeat(64), &[4, 5, 6]);
    *moved.checkpoint.borrow_mut() = Some(Box::new(|_| Err(Declined::Failed("timed out".into()))));
    app.save(
        &moved,
        folder.path(),
        Target::Folder,
        &first,
        Mode::Snapshot,
        Some(QUIT_PATIENCE),
    )
    .unwrap();
    let after = Location::new(folder.path()).read_document().unwrap();
    assert_eq!(overlay_of(folder.path()), [4, 5, 6]);
    assert!(after.resume().is_none());
}

#[test]
fn a_folder_of_another_workspace_and_a_card_that_runs_another_firmware_write_nothing() {
    let app = App::new();
    let folder = fixture();
    let before = fs::read(folder.path().join("workspace.json")).unwrap();
    let other = edited(&document(), |v| v["id"] = "another".into());
    assert!(
        app.save(
            &Card::new(&"1".repeat(64), &[]),
            folder.path(),
            Target::Folder,
            &other,
            Mode::None,
            None
        )
        .is_err()
    );
    let wrong = Card::new(&"9".repeat(64), &[1]);
    let renamed = edited(&document(), |v| {
        v["name"] = "Renamed".into();
        v["emulator"]["firmware"]["sha256"] = "1".repeat(64).into();
    });
    assert!(
        app.save(
            &wrong,
            folder.path(),
            Target::Folder,
            &renamed,
            Mode::Overlay,
            None
        )
        .is_err()
    );
    assert_eq!(
        fs::read(folder.path().join("workspace.json")).unwrap(),
        before
    );
    assert_eq!(fs::read_dir(folder.path().join("card")).unwrap().count(), 1);
}

#[test]
fn a_hardware_only_document_with_no_card_saves_as_it_is() {
    let app = App::new();
    let parent = tempfile::tempdir().unwrap();
    let device = device_profile::Registry::load().unwrap().devices()[0]
        .short
        .clone();
    let made = crate::workspace::create::create_hardware(
        &parent.path().join("Bench"),
        "Bench",
        &device,
        "Port",
    )
    .unwrap();
    let held = edited(&made.document, |v| {
        v["name"] = "Renamed".into();
        v["hardware"]["lastSeen"] =
            json!({"os": "1.0", "imageId": "x", "at": "2026-12-03T10:00:00Z"});
    });
    app.save(
        &Card::new(&"1".repeat(64), &[]),
        &made.root,
        Target::Folder,
        &held,
        Mode::None,
        None,
    )
    .unwrap();
    let back = Location::new(&made.root).read_document().unwrap();
    assert_eq!(back.name(), "Renamed");
    assert!(back.hardware().unwrap().last_seen().is_some());
    // there is no emulator to read a card of
    assert!(
        app.save(
            &Card::new(&"1".repeat(64), &[]),
            &made.root,
            Target::Folder,
            &held,
            Mode::Overlay,
            None
        )
        .is_err()
    );
}

#[test]
fn work_goes_to_the_working_folder_and_the_saved_folder_does_not_change_until_a_save() {
    let app = App::new();
    let folder = fixture();
    let before = fs::read(folder.path().join("workspace.json")).unwrap();
    let card = Card::new(&"1".repeat(64), &[4, 5, 6]);
    let edited_doc = edited(&document(), |v| v["name"] = "Edited".into());
    app.save(
        &card,
        folder.path(),
        Target::Working,
        &edited_doc,
        Mode::Overlay,
        None,
    )
    .unwrap();
    assert_eq!(
        fs::read(folder.path().join("workspace.json")).unwrap(),
        before
    );
    assert_eq!(
        fs::read_dir(folder.path().join("card")).unwrap().count(),
        1,
        "no overlay in the folder"
    );
    let working = Location::working(&app.workspaces(), document().id()).unwrap();
    let copy = working.read_document().unwrap();
    assert_eq!(copy.name(), "Edited");
    assert!(
        !working.root().join("card/base").exists(),
        "the base is the saved folder's: a mount finds it there"
    );
    // the Save takes the overlay (and what else the working folder holds) from there
    app.save(
        &Card::new(&"1".repeat(64), &[0]),
        folder.path(),
        Target::Folder,
        &copy,
        Mode::None,
        None,
    )
    .unwrap();
    assert_eq!(overlay_of(folder.path()), [4, 5, 6]);
    assert_eq!(
        Location::new(folder.path()).read_document().unwrap().name(),
        "Edited"
    );
    assert!(Location::new(folder.path()).has(&Blob::Base(base_sha())));
}

#[test]
fn a_quit_whose_checkpoint_runs_late_keeps_the_card_alone() {
    let app = App::new();
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    *card.checkpoint.borrow_mut() = Some(Box::new(|_| Err(Declined::TimedOut)));
    let mount = tempfile::tempdir().unwrap();
    quit_save(
        &card,
        &app.workspaces(),
        &app.slot(),
        folder.path().into(),
        document(),
        Some(mount.path().join("card.img")),
        QUIT_PATIENCE,
        &Monotonic,
    )
    .unwrap();
    assert_eq!(card.asked.get(), 1, "the running state is asked for");
    let kept = working_of(&app, "fixture");
    assert!(kept.read_document().unwrap().resume().is_none());
    assert_eq!(overlay_of(kept.root()), [1, 2, 3]);
}

fn quit(app: &App, root: &Path, doc: &Document, card: Option<&Card>) -> Result<Written, String> {
    let fake = Card::new(&"1".repeat(64), &[1, 2, 3]);
    quit_save(
        card.unwrap_or(&fake),
        &app.workspaces(),
        &app.slot(),
        root.into(),
        doc.clone(),
        card.map(|_| "live".into()),
        QUIT_PATIENCE,
        &Monotonic,
    )
}

fn working_of(app: &App, id: &str) -> Location {
    Location::working(&app.workspaces(), id).unwrap()
}

#[test]
fn a_quit_that_cannot_write_the_running_state_keeps_the_overlay_and_the_card_names_no_checkpoint() {
    let app = App::new();
    let folder = fixture();
    let mount = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let card = Card::new(&"1".repeat(64), &[9, 9]);
    let (m, s) = (mount.path().to_path_buf(), store.path().to_path_buf());
    let identity = Rc::new(RefCell::new(String::new()));
    *card.checkpoint.borrow_mut() = Some(Box::new(move |_| {
        Ok(controller_checkpoint(
            &m,
            &s,
            &[1, 2, 3],
            (b"cf-state", b"dsp-state"),
            &identity,
        ))
    }));
    // the working folder has no place for the pair: a file is where its folder goes
    let working = working_of(&app, "fixture");
    working.create().unwrap();
    fs::write(working.root().join("snapshots"), b"").unwrap();
    quit_save(
        &card,
        &app.workspaces(),
        &app.slot(),
        folder.path().into(),
        document(),
        Some(mount.path().join("card.img")),
        QUIT_PATIENCE,
        &Monotonic,
    )
    .unwrap();
    let kept = working.read_document().unwrap();
    assert!(kept.resume().is_none());
    assert!(
        kept.emulator().unwrap().checkpoint().is_some(),
        "the overlay is kept, not the document alone"
    );
    assert!(!mount.path().join(RESUME_KEY).exists());
}

#[test]
fn a_quit_whose_capture_fails_still_keeps_the_document() {
    let app = App::new();
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    // the card runs another firmware than the document pins: the capture is refused
    let page = edited(&document(), |v| {
        v["name"] = "Edited".into();
        v["emulator"]["firmware"]["sha256"] = "3".repeat(64).into();
    });
    assert!(
        app.save(
            &card,
            folder.path(),
            Target::Working,
            &page,
            Mode::Overlay,
            None
        )
        .is_err()
    );
    quit(&app, folder.path(), &page, Some(&card)).unwrap();
    let kept = working_of(&app, "fixture").read_document().unwrap();
    assert_eq!(kept.name(), "Edited");
    assert!(kept.emulator().unwrap().checkpoint().is_none());
}

#[test]
fn a_quit_keeps_a_card_that_changed_under_a_document_that_equals_the_saved_one_and_nothing_when_neither_did()
 {
    let app = App::new();
    let folder = fixture();
    let card = Card::new(&"1".repeat(64), &[1, 2, 3]);
    // the same document, no card: nothing to keep
    quit(&app, folder.path(), &document(), None).unwrap();
    assert!(!working_of(&app, "fixture").exists());
    // the same document, a card with writes: the overlay is kept
    quit(&app, folder.path(), &document(), Some(&card)).unwrap();
    let kept = working_of(&app, "fixture");
    let doc = kept.read_document().unwrap();
    let sha = doc.emulator().unwrap().checkpoint().unwrap().to_string();
    assert_eq!(
        fs::read(kept.root().join(format!("card/{sha}.overlay"))).unwrap(),
        [1, 2, 3]
    );
}
