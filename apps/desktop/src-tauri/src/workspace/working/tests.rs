use super::*;
use crate::workspace::bundle::tests::{document, edited, fixture};
use serde_json::json;

#[test]
fn an_id_that_is_not_one_plain_folder_name_is_refused() {
    let parent = Path::new("/state");
    assert!(Location::working(parent, ".digikit-workspace-a1b2").is_ok());
    for bad in ["", ".", "..", "a/b", "..\\x", "c:x", "a\nb"] {
        assert!(Location::working(parent, bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_working_copy_is_offered_only_when_its_document_differs_from_the_saved_one() {
    let saved = Location::new(fixture().keep());
    let state = tempfile::tempdir().unwrap();
    let working = Location::working(state.path(), "fixture").unwrap();
    let base = document();
    assert!(
        recovery(&working, &saved, &base).is_none(),
        "no working folder"
    );
    working.create().unwrap();
    fs::write(working.document_file(), base.bytes().unwrap()).unwrap();
    assert!(
        recovery(&working, &saved, &base).is_none(),
        "the same document"
    );
    // what the device last showed is not an edit
    let seen = edited(&document(), |v| {
        v["target"] = "hardware".into();
        v["hardware"] = json!({"port": "P", "lastSeen": {"os": "1", "at": "t"}});
    });
    let seen_again = edited(&seen, |v| v["hardware"]["lastSeen"]["at"] = "later".into());
    fs::write(working.document_file(), seen_again.bytes().unwrap()).unwrap();
    assert!(recovery(&working, &saved, &seen).is_none());
    let renamed = edited(&base, |v| v["name"] = "Edited".into());
    fs::write(working.document_file(), renamed.bytes().unwrap()).unwrap();
    let found = recovery(&working, &saved, &base).expect("a changed document is offered");
    assert!(found.recovered_ms >= found.saved_ms);
    assert_eq!(working.read_document().unwrap().id(), "fixture");
}

#[test]
fn the_slot_is_its_own_working_folder_and_discarding_a_working_folder_twice_is_fine() {
    let state = tempfile::tempdir().unwrap();
    let workspaces = state.path().canonicalize().unwrap();
    let slot = workspaces.join("unsaved");
    fs::create_dir(&slot).unwrap();
    fs::write(slot.join("workspace.json"), document().bytes().unwrap()).unwrap();
    let places = Places::of(&workspaces, &slot, &slot).unwrap();
    assert_eq!(places.saved.root(), places.working.root());
    assert_eq!(places.search().len(), 1);
    let folder = fixture();
    let saved = Places::of(&workspaces, &slot, folder.path()).unwrap();
    assert_eq!(
        saved.working.root(),
        workspaces.join("working").join("fixture")
    );
    assert_eq!(saved.search().len(), 2);
    discard(&saved.working).unwrap();
    saved.working.create().unwrap();
    discard(&saved.working).unwrap();
    assert!(!saved.working.exists());
    discard(&saved.working).unwrap();
}
