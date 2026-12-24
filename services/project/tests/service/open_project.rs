//! Which project is open (`OpenProject`): the pair the setter's hook records (slot and live stamp) against the pair the live image belongs to. The table is a unit test of
//! `open_project`; here the service acts on it.
use crate::save_order::*;
use crate::*;
use dkrt_sdk::logk::PROJECT_LOADED;
use dkrt_svc_project::dkp;

#[test]
fn a_load_of_the_open_project_brings_the_saved_values_back_once() {
    // the same slot with another live stamp: the user loads the open project again, or Overbridge loads a project from memory into it
    let mut r = loaded();
    assert_eq!(r.f().count(PROJECT_LOADED), 1);
    r.put(b"k", b"c1");
    assert_eq!(r.get(b"k"), b"c1");
    r.load_as(SLOT, b"SONG", L2);
    assert_eq!(r.get(b"k"), b"c0", "the unsaved change is gone");
    assert_eq!(
        r.f().count(PROJECT_LOADED),
        2,
        "one LOADED for the second load"
    );
    assert_eq!(r.p.status() & dkrt_svc_project::ST_DIRTY, 0);
    // the setter's call again with the same pair (the save wrapper calls it) is no load
    r.put(b"k", b"c2");
    r.hook_slot(SLOT);
    r.settle();
    assert_eq!(r.get(b"k"), b"c2");
    assert_eq!(r.f().count(PROJECT_LOADED), 2);
}

#[test]
fn a_save_as_keeps_the_live_stamp_and_is_no_load() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    // the wrapper calls the setter with the new slot and the stamp that did not change
    r.hook_slot(20);
    r.hook_save(20);
    r.settle();
    assert_eq!(r.f().count(PROJECT_LOADED), 1, "no load");
    assert_eq!(r.get(b"k"), b"c1");
    assert_eq!(r.p.slot(), 20);
    let h = dkp::check(&r.fr().store[&path(20, b"SONG")], DEV).unwrap();
    assert_eq!((h.slot, h.stamp), (20, L));
}

#[test]
fn a_new_project_leaves_the_open_one_and_its_first_save_binds_the_slot_without_a_load() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    // New: another stamp and no slot; then the wrapper sets the slot it saves into, with the same stamp, and saves
    r.live(b"NEW PROJECT", 0x70);
    r.hook_slot(u32::MAX);
    r.settle();
    assert_eq!(r.p.slot(), -1);
    let loads = r.f().count(PROJECT_LOADED);
    r.rec(20, b"NEW PROJECT", 0x70);
    r.hook_slot(20);
    r.hook_save(20);
    r.settle();
    assert_eq!(r.p.slot(), 20);
    assert_eq!(r.f().count(PROJECT_LOADED), loads, "a save, no load");
    assert!(
        r.p.scope_get(OWNER, b"k", &mut [0u8; 8]) < 0,
        "an empty project: the data of the open one is gone"
    );
    r.put(b"k", b"new");
    r.hook_save(20);
    r.settle();
    let h = dkp::check(&r.fr().store[&path(20, b"NEW PROJECT")], DEV).unwrap();
    assert_eq!((h.slot, h.stamp), (20, 0x70));
    assert_eq!(value_of(&r, &path(20, b"NEW PROJECT")), b"new");
    assert_eq!(
        value_of(&r, &path(SLOT, b"SONG")),
        b"c0",
        "the open project's file is untouched"
    );
}
