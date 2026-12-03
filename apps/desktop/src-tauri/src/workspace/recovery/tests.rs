use super::*;
use crate::workspace::bundle::{
    read, save_document,
    tests::{Card, edited, fixture},
};
use std::time::Duration;

#[test]
fn an_id_that_is_not_one_plain_folder_name_is_refused() {
    let parent = Path::new("/state");
    assert!(folder(parent, ".digikit-workspace-a1b2").is_ok());
    for bad in ["", ".", "..", "a/b", "..\\x", "c:x", "a\nb"] {
        assert!(folder(parent, bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_recovery_copy_holds_the_edits_and_the_card_and_the_saved_folder_stays_as_it_was() {
    let saved = fixture();
    let state = tempfile::tempdir().unwrap();
    let card = Card::new(&"0".repeat(64), &[4, 5, 6]);
    let base = read(saved.path()).unwrap().document;
    let manifest_before = fs::read(saved.path().join(MANIFEST)).unwrap();

    let held = edited(&base, |v| v["name"] = "Edited".into());
    let target = folder(state.path(), held.id()).unwrap();
    assert!(find(&target, saved.path()).is_none());
    fs::create_dir_all(target.join("card")).unwrap();
    let written = save_document(&card, &target, held, Some(Path::new("live")), None).unwrap();
    let checkpoint = written.document.checkpoint().unwrap().to_string();

    // the saved folder is untouched
    assert_eq!(
        fs::read(saved.path().join(MANIFEST)).unwrap(),
        manifest_before
    );
    let found = find(&target, saved.path()).unwrap();
    assert_eq!(found.document.name(), "Edited");
    assert!(found.recovered_ms >= found.saved_ms);

    // restoring brings the overlay where a mount finds it and returns the document; the folder's document is still not written
    let restored = restore(&target, saved.path()).unwrap();
    assert_eq!(restored.checkpoint(), Some(checkpoint.as_str()));
    assert!(
        saved
            .path()
            .join(format!("card/{checkpoint}.overlay"))
            .is_file()
    );
    assert_eq!(
        fs::read(saved.path().join(MANIFEST)).unwrap(),
        manifest_before
    );

    discard(&target).unwrap();
    assert!(find(&target, saved.path()).is_none());
    discard(&target).unwrap();
}

#[test]
fn a_recovery_copy_written_after_the_saved_document_is_the_newer_one() {
    let saved = fixture();
    let state = tempfile::tempdir().unwrap();
    let card = Card::new(&"0".repeat(64), &[]);
    let base = read(saved.path()).unwrap().document;
    let target = folder(state.path(), base.id()).unwrap();
    fs::create_dir_all(target.join("card")).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    save_document(&card, &target, base, None, None).unwrap();
    let found = find(&target, saved.path()).unwrap();
    assert!(found.recovered_ms > found.saved_ms);
}
