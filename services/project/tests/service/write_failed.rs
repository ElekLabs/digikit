//! A write that fails: what stays on the card, what is tried again and what the user is told (the SAVED event, the status bits and a toast; the project stays unsaved and the next save
//! writes it again).
use crate::save_order::*;
use crate::*;
use dkrt_sdk::logk::PROJECT_SAVED;
use dkrt_sdk::proto::E_WRITE;
use dkrt_svc_project::{ST_DIRTY, ST_FILE};

#[test]
fn a_full_card_at_the_save_leaves_the_file_and_tells_the_user_it_is_unsaved() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    let before = r.fr().store.clone();
    r.f().fail_create = Some(E_WRITE);
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(r.fr().store, before);
    // told: the event carries the status, the project is dirty, the user sees a toast once; tried again: only by the next save
    assert_eq!(r.f().last(PROJECT_SAVED)[3] as i32, E_WRITE);
    assert_ne!(r.p.status() & ST_DIRTY, 0);
    assert_eq!(r.f().toasts.len(), 1);
    let tries = r.f().creates;
    for _ in 0..5 {
        r.pass();
        r.f().now += 2000;
    }
    assert_eq!(r.f().creates, tries);
    // the card has room again: the next save writes the edit
    r.f().fail_create = None;
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(value_of(&r, &path(SLOT, b"SONG")), b"c1");
    assert_eq!(r.fr().store.len(), 1);
    assert_eq!(r.p.status(), ST_FILE);
}

#[test]
fn a_save_the_store_refused_for_good_is_told_and_a_load_after_it_touches_no_other_file() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.rec(5, b"OTHER", 0x20);
    r.f().store.insert(
        path(5, b"OTHER"),
        file_bytes(5, b"OTHER", 0x20, 2, &[(b"test/owner/k", b"other")]),
    );
    let before = r.fr().store.clone();
    r.f().refuse_list = 1;
    r.f().refuse_status = E_WRITE;
    r.hook_save(SLOT);
    r.settle();
    r.load_as(5, b"OTHER", 0x21);
    assert_eq!(r.f().toasts.len(), 1, "the user is told once");
    assert_eq!(r.fr().store, before);
    assert_eq!(r.get(b"k"), b"other");
}
