use crate::{Busy, Category, Mismatch, ModuleEntry, Pending, Status};

fn entry() -> ModuleEntry<'static> {
    ModuleEntry::new("a/b", "b", Category::OTHER)
}

#[test]
fn a_module_too_big_says_so_before_anything_else() {
    let mut e = entry();
    e.loaded = true;
    e.pending = Pending::Unload;
    e.too_big = true;
    assert_eq!(e.status(), Some(Status::TooBig));
}

#[test]
fn a_module_that_does_not_load_says_so_before_the_fit_and_the_selection() {
    let mut e = entry();
    e.incompatible = true;
    e.too_big = true;
    e.mismatch = Mismatch::NotLoaded;
    assert_eq!(e.status(), Some(Status::NotCompatible));
}

#[test]
fn a_held_module_says_restart_needed_over_the_selection() {
    let mut e = entry();
    e.loaded = true;
    e.pending = Pending::Unload;
    e.restart = true;
    assert_eq!(e.status().map(Status::word), Some("RESTART NEEDED"));
}

#[test]
fn a_pending_change_is_said_before_loaded_and_a_plain_module_has_none() {
    let mut e = entry();
    assert_eq!(e.status(), None);
    e.pending = Pending::Load;
    assert_eq!(e.status().map(Status::word), Some("WILL LOAD"));
    e.loaded = true;
    e.pending = Pending::Unload;
    assert_eq!(e.status().map(Status::word), Some("WILL UNLOAD"));
    e.pending = Pending::None;
    assert_eq!(e.status().map(Status::word), Some("LOADED"));
}

#[test]
fn the_check_is_on_for_a_loaded_module_unless_an_unload_is_pending() {
    let mut e = entry();
    assert!(!e.ticked());
    e.pending = Pending::Load;
    assert!(e.ticked());
    e.loaded = true;
    e.pending = Pending::None;
    assert!(e.ticked());
    e.pending = Pending::Unload;
    assert!(!e.ticked());
}

#[test]
fn the_c_word_is_the_word_ended_by_a_nul() {
    let p = Status::WillLoad.c_word();
    let bytes = unsafe { core::slice::from_raw_parts(p, "WILL LOAD".len() + 1) };
    assert_eq!(&bytes[..9], b"WILL LOAD");
    assert_eq!(bytes[9], 0);
}

#[test]
fn a_running_job_then_a_mismatch_come_before_the_rest() {
    let mut e = entry();
    e.too_big = true;
    e.mismatch = Mismatch::UnloadsAtRestart;
    assert_eq!(e.status(), Some(Status::UnloadsAtRestart));
    e.mismatch = Mismatch::NotLoaded;
    assert_eq!(e.status(), Some(Status::NotLoaded));
    for (busy, want) in [
        (Busy::Waiting, Status::Waiting),
        (Busy::Loading, Status::Loading),
        (Busy::Unloading, Status::Unloading),
    ] {
        e.busy = Some(busy);
        assert_eq!(e.status(), Some(want));
    }
}

#[test]
fn every_status_has_its_own_word() {
    for (i, a) in Status::ALL.iter().enumerate() {
        for b in &Status::ALL[i + 1..] {
            assert_ne!(a.word(), b.word());
        }
    }
}

#[test]
fn a_saved_module_that_did_not_load_offers_to_unload_it() {
    let mut e = entry();
    e.mismatch = Mismatch::NotLoaded;
    assert!(e.ticked());
    e.loaded = true;
    e.mismatch = Mismatch::UnloadsAtRestart;
    assert!(!e.ticked());
}
