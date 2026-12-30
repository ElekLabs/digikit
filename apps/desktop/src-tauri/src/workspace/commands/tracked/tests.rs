use super::Tracked;
use crate::workspace::{
    bundle::tests::{Card, controller_checkpoint, document, fixture},
    location::Location,
    quit::{Quit, Request},
    resume::Monotonic,
};
use std::{cell::RefCell, rc::Rc};

#[test]
fn discarding_a_workspace_drops_its_tracked_document_and_only_its_own() {
    let tracked = Tracked::default();
    tracked.hold(Some((document(), "/folder".into()))).unwrap();
    tracked.forget("another").unwrap();
    assert!(tracked.0.lock().unwrap().is_some());
    tracked.forget("fixture").unwrap();
    assert!(tracked.0.lock().unwrap().is_none());
}

/// What the exit fallback finds in the slot after the quit `quit`, with a card that runs and can be checkpointed: whether the running
/// state was asked for, and whether the slot holds one.
fn exit_after(quit: &Quit) -> (bool, bool) {
    let workspaces = tempfile::tempdir().unwrap();
    let parent = workspaces.path().canonicalize().unwrap();
    let slot = parent.join("unsaved");
    std::fs::create_dir(&slot).unwrap();
    let folder = fixture();
    let mount = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let mut card = Card::new(&"1".repeat(64), &[9, 9]);
    card.running = Some(mount.path().join("card.img"));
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
    // the slot takes its card base from the fixture's folder
    for entry in ["card", "workspace.json"] {
        let from = folder.path().join(entry);
        if from.is_dir() {
            crate::workspace::blob::copy_folder(&from, &slot.join(entry)).unwrap();
        } else {
            std::fs::copy(from, slot.join(entry)).unwrap();
        }
    }
    let tracked = Tracked::default();
    tracked.hold(Some((document(), slot.clone()))).unwrap();
    tracked
        .keep(&card, &parent, &slot, quit, &Monotonic)
        .unwrap();
    let kept = Location::new(&slot).read_document().unwrap();
    (card.asked.get() == 1, kept.resume().is_some())
}

#[test]
fn a_quit_the_page_did_not_decide_keeps_the_running_state() {
    // Quit in the Dock or a logout: nobody was asked
    assert_eq!(exit_after(&Quit::default()), (true, true));
    // a page that does not answer
    let quit = Quit::default();
    let Request::Ask(id) = quit.request() else {
        panic!()
    };
    assert!(quit.expired(id));
    assert_eq!(exit_after(&quit), (true, true));
    // a page that failed, or could not read the card it was to keep
    let quit = Quit::default();
    quit.fail();
    assert_eq!(exit_after(&quit), (true, true));
}

#[test]
fn a_quit_the_page_decided_takes_no_second_checkpoint_and_writes_nothing() {
    let quit = Quit::default();
    quit.answer(true);
    assert_eq!(exit_after(&quit), (false, false));
}
