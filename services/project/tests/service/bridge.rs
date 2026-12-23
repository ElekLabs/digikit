//! The bridge, the copy of a loaded file under the live stamp the load gave: it exists only while its project is current, it keeps the write counter of the file it copies, and its name
//! is marked after the slot number, where no project name reaches.
use crate::save_order::*;
use crate::*;
use dkrt_sdk::logk::PROJECT_LOADED;

const OTHER: u32 = 5;

fn put_other(r: &mut Rig) {
    r.rec(OTHER, b"OTHER", 0x20);
    r.f().store.insert(
        path(OTHER, b"OTHER"),
        file_bytes(
            OTHER as u8,
            b"OTHER",
            0x20,
            2,
            &[(b"test/owner/k", b"other")],
        ),
    );
}

fn files_of_slot(r: &Rig, slot: u32) -> Vec<Vec<u8>> {
    let number = format!("{:03}", slot + 1);
    r.fr()
        .store
        .keys()
        .filter(|p| p.starts_with(format!("projects/{number}").as_bytes()))
        .cloned()
        .collect()
}

/// `SONG` is loaded while the store is busy: the bridge write waits for its retry.
fn song_loaded_with_the_bridge_waiting() -> Rig {
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    put_other(&mut r);
    r.live(b"SONG", L);
    r.f().busy = true;
    r.hook_slot(SLOT);
    while r.f().count(PROJECT_LOADED) == 0 {
        r.pass();
    }
    // the bridge write runs and the store refuses it
    for _ in 0..20 {
        if r.f().creates > 0 {
            break;
        }
        r.pass();
    }
    assert!(r.f().creates > 0, "the bridge write did not start");
    r
}

fn free_the_store(r: &mut Rig) {
    r.f().busy = false;
    r.f().now += 5000;
    r.settle();
}

#[test]
fn a_project_name_with_a_dot_is_a_project_file_and_is_archived_not_taken_for_a_bridge() {
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG.b", T);
    r.f().store.insert(
        path(SLOT, b"SONG.b"),
        file_bytes(SLOT as u8, b"SONG.b", T, 3, &[(b"test/owner/k", b"c0")]),
    );
    r.hook_clear(SLOT);
    r.settle();
    assert_eq!(files_of_slot(&r, SLOT).len(), 0);
    assert_eq!(r.fr().store.len(), 1, "{:?}", r.fr().store.keys());
    assert!(r
        .fr()
        .store
        .keys()
        .all(|p| p.starts_with(b"projects/archive/")));
}

#[test]
fn the_bridge_keeps_the_write_counter_of_the_file_it_copies() {
    let r = loaded();
    assert_eq!(head(&r, &bpath(SLOT, b"SONG")).counter, 3);
}

#[test]
fn between_two_files_of_one_slot_and_stamp_the_higher_counter_wins_and_a_tie_goes_to_the_normal_file(
) {
    let setup = |normal: u32, bridge: u32| {
        let mut r = Rig::new();
        r.rec_live(SLOT, b"SONG", L);
        r.f()
            .store
            .insert(path(SLOT, b"SONG"), file(L, normal, b"normal"));
        r.f()
            .store
            .insert(bpath(SLOT, b"SONG"), file(L, bridge, b"bridge"));
        r.load(SLOT);
        r.get(b"k")
    };
    assert_eq!(setup(5, 5), b"normal");
    assert_eq!(setup(5, 6), b"bridge");
    assert_eq!(setup(6, 5), b"normal");
}

#[test]
fn a_bridge_found_at_a_load_that_is_not_the_projects_file_is_removed_and_not_archived() {
    // a bridge of an earlier run: the live stamps repeat after each start, this one belongs to nothing
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    r.f()
        .store
        .insert(bpath(SLOT, b"SONG"), file(0x1111, 3, b"stale"));
    r.rec_live(SLOT, b"SONG", T);
    r.load(SLOT);
    assert_eq!(files_of_slot(&r, SLOT), [path(SLOT, b"SONG")]);
    assert_eq!(r.fr().store.len(), 1);
}

#[test]
fn a_bridge_goes_when_another_project_becomes_current() {
    let mut r = loaded();
    put_other(&mut r);
    r.live(b"OTHER", 0x31);
    r.load(OTHER);
    assert_eq!(files_of_slot(&r, SLOT), [path(SLOT, b"SONG")]);
    assert_eq!(value_of(&r, &path(SLOT, b"SONG")), b"c0");
    assert_eq!(r.get(b"k"), b"other");
}

#[test]
fn a_bridge_is_kept_when_the_stock_save_made_it_the_only_file_that_matches_its_slot() {
    // the stock save ended and our write failed: the slot's record carries the live stamp, and only the bridge has it
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.f().fail_create = Some(dkrt_sdk::proto::E_WRITE);
    r.hook_save(SLOT);
    r.settle();
    stock_saved(&mut r, L);
    r.f().fail_create = None;
    put_other(&mut r);
    r.live(b"OTHER", 0x31);
    r.load(OTHER);
    assert!(r.fr().store.contains_key(&bpath(SLOT, b"SONG")));
    // the project comes back with the values of its last saved file
    r.live(b"SONG", L2);
    r.load(SLOT);
    assert_eq!(r.get(b"k"), b"c0");
    // and the bridge became the normal file, so no `b` name is the only file of a slot
    assert!(r.fr().store.contains_key(&path(SLOT, b"SONG")));
}

#[test]
fn a_load_of_the_slot_that_is_current_does_not_drop_the_bridge_that_is_wanted() {
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    r.live(b"SONG", L);
    r.hook_slot(SLOT);
    while r.f().count(PROJECT_LOADED) == 0 {
        r.pass();
    }
    // the stock setter is called again with the slot that is current, before the bridge was written
    r.hook_slot(SLOT);
    r.settle();
    assert!(r.fr().store.contains_key(&bpath(SLOT, b"SONG")));
}

#[test]
fn a_bridge_write_that_runs_is_finished_by_a_load_and_the_bridge_is_removed_after_it() {
    let mut r = song_loaded_with_the_bridge_waiting();
    r.live(b"OTHER", 0x31);
    r.hook_slot(OTHER);
    r.pass();
    free_the_store(&mut r);
    assert_eq!(files_of_slot(&r, SLOT), [path(SLOT, b"SONG")]);
    assert_eq!(r.get(b"k"), b"other");
}
