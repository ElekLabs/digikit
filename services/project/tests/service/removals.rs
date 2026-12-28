//! A removal of the user's takes the entry off the open project's list at once, in RAM: the restore does not load it back, a stock save writes the list as it is, and another
//! project, or the same one loaded again, brings its own list.
use crate::module_list::written_modules;
use crate::remembered::*;
use crate::*;
use dkrt_sdk::proto::E_FULL;

const SONG: &[u8] = b"SONG";

/// The user saves the open project into slot 30: the stamp stays.
fn save_as(r: &mut Rig) {
    r.rec(30, SONG, 0x77);
    r.hook_slot(30);
    r.hook_save(30);
}

fn saved_in(r: &Rig, slot: u32) -> Vec<String> {
    written_modules(r, slot, SONG)
        .into_iter()
        .map(|(id, _)| String::from_utf8(id).unwrap())
        .collect()
}

/// The project has no file: `a/x` was loaded by the user and a reload put it in the list.
#[test]
fn a_module_unloaded_in_a_project_without_a_file_stays_out_and_is_not_in_the_first_save() {
    let mut r = Rig::new();
    r.rec(7, SONG, 0x77);
    r.load(7);
    user_has(&mut r, "a/x");
    job(&mut r, Work::Reload(b"a/x".to_vec()));
    unload(&mut r, "a/x");
    assert!(loaded(&r).is_empty());
    user_has(&mut r, "c/z");
    assert_eq!(save(&mut r), ["c/z"]);
}

#[test]
fn a_module_unloaded_after_a_save_as_whose_write_failed_stays_out() {
    let mut r = project_of(&["a/x", "b/y"]);
    r.load(7);
    r.f().fail_create = Some(E_FULL);
    save_as(&mut r);
    r.settle();
    unload(&mut r, "a/x");
    assert_eq!(loaded(&r), ["b/y"]);
    r.f().fail_create = None;
    r.hook_save(30);
    r.settle();
    assert_eq!(saved_in(&r, 30), ["b/y"]);
}

/// The file of the write in flight holds the list as it was frozen; the next save writes the removal.
#[test]
fn a_module_unloaded_while_the_write_of_a_save_as_is_in_flight_stays_out() {
    let mut r = project_of(&["a/x", "b/y"]);
    r.load(7);
    save_as(&mut r);
    for _ in 0..20 {
        if r.fr().posted {
            break;
        }
        r.p.pass();
    }
    assert!(r.fr().posted, "the write was posted");
    unload_now(&mut r, "a/x");
    r.pump();
    run(&mut r);
    assert_eq!(loaded(&r), ["b/y"]);
    assert_eq!(saved_in(&r, 30), ["a/x", "b/y"]);
    r.hook_save(30);
    r.settle();
    assert_eq!(saved_in(&r, 30), ["b/y"]);
}

/// An unload that happens while no pass of the rig runs (the write stays posted).
fn unload_now(r: &mut Rig, id: &str) {
    r.f().loaded.retain(|(loaded, _)| loaded != id.as_bytes());
    untick(r, id);
}

#[test]
fn the_same_slot_loaded_again_without_a_save_brings_an_unloaded_module_back() {
    let mut r = project_of(&["a/x"]);
    r.load(7);
    unload(&mut r, "a/x");
    r.live(SONG, 0x99);
    r.load(7);
    assert_eq!(loaded(&r), ["a/x"]);
}
