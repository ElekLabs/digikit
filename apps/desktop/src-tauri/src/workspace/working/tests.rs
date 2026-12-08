use super::*;
use crate::workspace::{
    bundle::tests::{document, edited, fixture},
    document::user_edited,
};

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

/// The same cases as the page (`workspace-document.test.ts`): the two predicates over the machine's fields; a list that drifts fails a case.
#[test]
fn the_two_predicates_are_the_shared_cases() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../ui/tests/fixtures/workspace-documents.json"
    ))
    .unwrap();
    let base = &fixture["expect"]["full"];
    for case in fixture["changes"].as_array().unwrap() {
        let mut changed = base.clone();
        for (path, value) in case["set"].as_object().unwrap() {
            let (parents, last) = path.rsplit_once('.').unwrap_or(("", path));
            let parent = parents
                .split('.')
                .filter(|key| !key.is_empty())
                .fold(&mut changed, |at, key| &mut at[key]);
            if value.is_null() {
                parent.as_object_mut().unwrap().remove(last);
            } else {
                parent[last] = value.clone();
            }
        }
        let (a, b) = (
            Document::from_value(base.clone()).unwrap(),
            Document::from_value(changed).unwrap(),
        );
        assert_eq!(
            user_edited(&a, &b),
            case["edited"],
            "edited: {}",
            case["name"]
        );
        assert_eq!(newer(&a, &b), case["newer"], "newer: {}", case["name"]);
    }
}

#[test]
fn card_only_work_is_offered_for_recovery() {
    let saved = Location::new(fixture().keep());
    let state = tempfile::tempdir().unwrap();
    let working = Location::working(state.path(), "fixture").unwrap();
    working.create().unwrap();
    let base = document();
    let moved = edited(&base, |v| {
        v["emulator"]["card"]["checkpoint"] = "1".repeat(64).into();
    });
    fs::write(working.document_file(), moved.bytes().unwrap()).unwrap();
    assert!(recovery(&working, &saved, &base).is_some());
}
