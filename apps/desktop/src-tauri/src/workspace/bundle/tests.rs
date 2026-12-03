//! Shared fakes and fixtures of the workspace tests: a working card that answers from values, a saved folder in the layout, and the
//! controller's side of a checkpoint.
use super::*;
use crate::workspace::{
    blob::{Blob, Disk},
    document::Origin,
    location::Location,
    persist::persist,
    source::Source,
};
use digi_control::{
    cards::{PRIVATE_CARD_MARKER, RESUME_KEY},
    controller::overlay_path,
};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use tempfile::TempDir;

type CheckpointFn = Box<dyn Fn(&Path) -> Result<ResumePoint, Declined>>;

pub(in crate::workspace) struct Card {
    pub(in crate::workspace) image: String,
    bytes: RefCell<Vec<u8>>,
    /// What a checkpoint does here (none: the default, declining as a runtime with no pair does), and how often it was asked.
    pub(in crate::workspace) checkpoint: RefCell<Option<CheckpointFn>>,
    pub(in crate::workspace) asked: Cell<usize>,
}

impl Card {
    pub(in crate::workspace) fn new(image: &str, bytes: &[u8]) -> Self {
        Self {
            image: image.into(),
            bytes: RefCell::new(bytes.to_vec()),
            checkpoint: Default::default(),
            asked: Default::default(),
        }
    }

    pub(in crate::workspace) fn write(&self, bytes: &[u8]) {
        *self.bytes.borrow_mut() = bytes.to_vec();
    }
}

impl WorkingCard for Card {
    fn path(&self) -> Result<PathBuf, String> {
        Err("no default card".into())
    }

    fn read(&self, _: &Path) -> Result<CardCheckpoint, String> {
        Ok(CardCheckpoint::new(
            self.bytes.borrow().clone(),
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

/// The base card of the fixtures.
pub(in crate::workspace) const BASE_BYTES: [u8; 512] = [7; 512];

pub(in crate::workspace) fn base_sha() -> String {
    sha256_hex(&BASE_BYTES)
}

/// A document of an emulator workspace on `/missing/firmware.syx` whose base card is `BASE_BYTES`.
pub(in crate::workspace) fn document() -> Document {
    let fw = Firmware::new("/missing/firmware.syx".into(), "0".repeat(64), true, false);
    let mut doc = Document::new(
        "fixture".into(),
        "Untitled Workspace".into(),
        "fixture".into(),
        fw,
        Origin::Built,
    );
    doc.emulator_mut()
        .unwrap()
        .set_base_sha256(Some(base_sha()));
    doc
}

/// A saved workspace folder in the layout: the document and its base card.
pub(in crate::workspace) fn fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let base = Blob::Base(base_sha());
    let file = dir.path().join("held-base");
    fs::write(&file, BASE_BYTES).unwrap();
    let location = Location::new(dir.path());
    persist(
        &Disk,
        &location,
        &document(),
        &[Source::Held(base, file.clone())],
        &[],
    )
    .unwrap();
    fs::remove_file(file).unwrap();
    dir
}

/// A saved folder as it was written before the hash names: `card/base.img`, and a document with no base hash.
pub(in crate::workspace) fn legacy_fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("card")).unwrap();
    fs::write(dir.path().join("card/base.img"), BASE_BYTES).unwrap();
    let mut value = serde_json::to_value(document()).unwrap();
    value["emulator"]["card"]
        .as_object_mut()
        .unwrap()
        .remove("baseSha256");
    fs::write(dir.path().join("workspace.json"), value.to_string()).unwrap();
    dir
}

/// The identity a built card is named by: the builder's, not the file's content hash.
pub(in crate::workspace) const BUILT_IDENTITY: &str =
    "ac471f52ac471f52ac471f52ac471f52ac471f52ac471f52ac471f52ac471f52";

/// A saved folder of a built card before the hash names: `card/base.img`, and a document that names the builder's identity, which
/// differs from the file's content hash.
pub(in crate::workspace) fn built_legacy_fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("card")).unwrap();
    fs::write(dir.path().join("card/base.img"), BASE_BYTES).unwrap();
    let mut doc = document();
    doc.emulator_mut()
        .unwrap()
        .set_base_sha256(Some(BUILT_IDENTITY.into()));
    fs::write(dir.path().join("workspace.json"), doc.bytes().unwrap()).unwrap();
    dir
}

/// The controller's side of a checkpoint, as far as the card goes: the merged overlay, the marker and the token written beside the image
/// in the mount, the pair in a store folder, and the identity the controller keys the saved state by.
pub(in crate::workspace) fn controller_checkpoint(
    mount: &Path,
    store: &Path,
    overlay: &[u8],
    pair: (&[u8], &[u8]),
    identity: &RefCell<String>,
) -> ResumePoint {
    let card = mount.join("card.img");
    if !card.exists() {
        fs::write(&card, BASE_BYTES).unwrap();
    }
    fs::write(overlay_path(&card), overlay).unwrap();
    fs::write(mount.join(PRIVATE_CARD_MARKER), "used").unwrap();
    fs::write(mount.join(RESUME_KEY), "token-1").unwrap();
    fs::write(store.join("digi-audio-m5.snap"), pair.0).unwrap();
    fs::write(store.join("digi-audio-m5.snap.dsp"), pair.1).unwrap();
    *identity.borrow_mut() = digi_control::controller::card_identity(&card).unwrap();
    ResumePoint {
        token: "token-1".into(),
        main: "m".repeat(64),
        core: "core".into(),
        dir: store.to_path_buf(),
    }
}
