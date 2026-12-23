//! A write that fails with the bridge on the card: what stays on the card, what is tried again and what the user is told (the status bits and the SAVED event; there is no toast for a
//! save, the project stays unsaved and the next save writes it again).
use crate::save_order::*;
use crate::*;
use dkrt_sdk::logk::PROJECT_SAVED;
use dkrt_sdk::proto::E_WRITE;
use dkrt_svc_project::{ST_DIRTY, ST_FILE};

#[test]
fn a_full_card_at_the_save_leaves_the_files_and_the_bridge_and_tells_unsaved() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    let before = r.fr().store.clone();
    r.f().fail_create = Some(E_WRITE);
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(r.fr().store, before);
    // told: the event carries the status, the project is dirty; tried again: only by the next save
    assert_eq!(r.f().last(PROJECT_SAVED)[3] as i32, E_WRITE);
    assert_ne!(r.p.status() & ST_DIRTY, 0);
    let tries = r.f().creates;
    for _ in 0..5 {
        r.pass();
        r.f().now += 2000;
    }
    assert_eq!(r.f().creates, tries);
    // the card has room again: the next save writes the edit and removes the bridge
    r.f().fail_create = None;
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(value_of(&r, &dkp_path()), b"c1");
    assert_eq!(r.fr().store.len(), 1);
    assert_eq!(r.p.status(), ST_FILE);
}

#[test]
fn a_full_card_at_the_load_leaves_no_bridge_and_does_not_try_again() {
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    r.live(b"SONG", L);
    r.f().fail_create = Some(E_WRITE);
    r.load(SLOT);
    assert_eq!(r.fr().store.len(), 1);
    let tries = r.f().creates;
    for _ in 0..5 {
        r.pass();
        r.f().now += 2000;
    }
    assert_eq!(r.f().creates, tries, "a failed copy is not repeated");
    // the project works: a save writes it
    r.f().fail_create = None;
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(value_of(&r, &dkp_path()), b"c1");
    assert_eq!(r.fr().store.len(), 1);
}

#[test]
fn a_failed_clean_up_leaves_the_new_file_with_the_bridge_and_the_higher_counter_wins() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.f().fail_delete = Some(E_WRITE);
    r.hook_save(SLOT);
    r.settle();
    // the file was written, the bridge could not be removed: told by the status, unsaved as far as the service knows
    assert_eq!(r.f().last(PROJECT_SAVED)[3] as i32, E_WRITE);
    assert_eq!(head(&r, &dkp_path()).counter, 4);
    assert!(r.fr().store.contains_key(&bpath(SLOT, b"SONG")));
    stock_saved(&mut r, L);
    // a cut now: both files carry the record, and the new one has the higher counter
    assert_eq!(restart(&mut r), Some(b"c1".to_vec()));
}

fn dkp_path() -> Vec<u8> {
    path(SLOT, b"SONG")
}
