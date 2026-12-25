//! A save is a fact of the moment of the stock save's exit (docs/design/digikit-project.md section 9, "Save order"): the slot, the live stamp, the name and the clock are those of the
//! exit, and the image written is the one of the project that was current then, whatever the user loaded since and whatever held the queue.
use crate::*;
use dkrt_sdk::logk::{PROJECT_IGNORED, PROJECT_LOADED, PROJECT_SAVED};
use dkrt_svc_project::dkp::{self, Ignore, TOAST_SAVE_FAILED};

const SONG: u32 = 12;
const OTHER: u32 = 5;
/// The stamp of `SONG`'s file, the live stamp the load gave it, and the live stamp of the project loaded after it.
const T: u32 = 0x9;
const L: u32 = 0x4d;
const L_OTHER: u32 = 0x31;

fn value_of(r: &Rig, p: &[u8]) -> Vec<u8> {
    let mut image = vec![0u8; dkp::AREA];
    let bytes = &r.fr().store[p];
    image[..bytes.len()].copy_from_slice(bytes);
    let mut out = [0u8; 64];
    let n = dkp::get(&image, OWNER, b"k", &mut out);
    out[..n as usize].to_vec()
}

fn archived(r: &Rig) -> Vec<Vec<u8>> {
    r.fr()
        .store
        .keys()
        .filter(|p| p.starts_with(b"projects/archive/"))
        .cloned()
        .collect()
}

/// `SONG` is loaded from its file and edited while a busy store holds the queue: whatever is queued waits for the store.
fn song_edited_with_the_queue_held() -> Rig {
    let mut r = Rig::new();
    r.rec(SONG, b"SONG", T);
    r.f().store.insert(
        path(SONG, b"SONG"),
        file_bytes(SONG as u8, b"SONG", T, 3, &[(b"test/owner/k", b"c0")]),
    );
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
    r.live(b"SONG", L);
    r.f().busy = true;
    r.hook_slot(SONG);
    while r.f().count(PROJECT_LOADED) == 0 {
        r.pass();
    }
    r.pass();
    r.pass();
    r.put(b"k", b"c1");
    r
}

/// The store is free again after it answered busy to the write: the service has taken that answer by then, and its retry time has passed.
fn free_the_store(r: &mut Rig) {
    r.pass();
    r.pass();
    r.f().busy = false;
    r.f().now += 5000;
    r.settle();
}

/// The user saves `SONG` and loads `OTHER` before the service wrote: the store is free again after that.
fn save_then_load_other(r: &mut Rig) {
    r.hook_save(SONG);
    r.pass();
    r.live(b"OTHER", L_OTHER);
    r.hook_slot(OTHER);
    r.pass();
    free_the_store(r);
}

#[test]
fn a_project_loaded_after_a_save_does_not_take_the_saves_slot_or_image() {
    let mut r = song_edited_with_the_queue_held();
    save_then_load_other(&mut r);
    // the save went first: its slot, name, stamp and image are those of the exit
    let h = dkp::check(&r.fr().store[&path(SONG, b"SONG")], DEV).unwrap();
    assert_eq!((h.slot, h.stamp, h.name), (SONG as u8, L, n16(b"SONG")));
    assert_eq!(value_of(&r, &path(SONG, b"SONG")), b"c1");
    assert!(archived(&r).is_empty(), "{:?}", archived(&r));
    // and the load came after it
    assert_eq!(r.get(b"k"), b"other");
}

#[test]
fn the_time_of_a_save_runs_from_its_own_exit_and_a_newer_save_replaces_an_older_one() {
    let mut r = song_edited_with_the_queue_held();
    r.hook_save(SONG);
    r.pass();
    r.f().now += 300;
    r.put(b"k", b"c2");
    r.hook_save(SONG);
    r.pass();
    let exit = r.f().now;
    free_the_store(&mut r);
    let saved = r.f().last(PROJECT_SAVED);
    assert_eq!(saved[4], r.f().now - exit);
    assert_eq!(value_of(&r, &path(SONG, b"SONG")), b"c2");
}

fn ignored(r: &mut Rig, reason: Ignore) -> Vec<[u32; 5]> {
    r.f()
        .logs
        .iter()
        .filter(|(kind, args)| *kind == PROJECT_IGNORED && args[1] == reason as u32)
        .map(|(_, args)| *args)
        .collect()
}

#[test]
fn a_save_of_another_slot_does_not_replace_a_queued_save_and_both_write() {
    let mut r = song_edited_with_the_queue_held();
    r.hook_save(SONG);
    r.pass();
    r.hook_save(30);
    r.pass();
    free_the_store(&mut r);
    // no put between the two saves: one image serves both
    assert_eq!(value_of(&r, &path(SONG, b"SONG")), b"c1");
    assert_eq!(value_of(&r, &path(30, b"SONG")), b"c1");
}

#[test]
fn two_saves_with_an_edit_between_them_both_write_the_live_project_as_it_is_then() {
    let mut r = song_edited_with_the_queue_held();
    r.hook_save(SONG);
    r.pass();
    r.put(b"k", b"c2");
    r.hook_save(30);
    r.pass();
    free_the_store(&mut r);
    // no load came between the saves: both are saves of the one live project, and both files hold what it is when they are written
    assert_eq!(value_of(&r, &path(SONG, b"SONG")), b"c2");
    assert_eq!(value_of(&r, &path(30, b"SONG")), b"c2");
    for slot in [SONG, 30] {
        let h = dkp::check(&r.fr().store[&path(slot, b"SONG")], DEV).unwrap();
        assert_eq!((h.slot, h.stamp), (slot as u8, L), "slot {slot}");
    }
}

#[test]
fn a_full_queue_says_which_event_it_dropped() {
    let mut r = song_edited_with_the_queue_held();
    // the first save is running against the busy store; the next seven fill the queue and push the oldest out
    r.hook_save(20);
    for _ in 0..4 {
        r.pass();
    }
    for slot in 21..=27 {
        r.hook_save(slot);
        r.pass();
    }
    assert_eq!(ignored(&mut r, Ignore::QueueFull), [[21, 10, 0, 0, 0]]);
    assert_eq!(r.f().toasts, [TOAST_SAVE_FAILED], "a dropped save is told");
}

#[test]
fn a_save_and_a_load_of_another_slot_in_one_pass_write_the_saved_project_under_its_slots_name() {
    let mut r = song_edited_with_the_queue_held();
    r.f().busy = false;
    r.hook_save(SONG);
    r.live(b"OTHER", L_OTHER);
    r.hook_slot(OTHER);
    r.settle();
    assert_eq!(value_of(&r, &path(SONG, b"SONG")), b"c1");
    assert!(r.f().toasts.is_empty());
    assert_eq!(r.get(b"k"), b"other");
}

const COPY: u32 = 4;

/// A save of slot 20 runs against the busy store, so that what comes after it waits in the queue; the live project is `SONG` again then.
fn another_save_holds_the_queue(r: &mut Rig) {
    r.live(b"BLOCK", 0x70);
    r.hook_save(20);
    for _ in 0..4 {
        r.pass();
    }
    r.live(b"SONG", L);
    r.rec(SONG, b"SONG", L);
}

#[test]
fn a_paste_after_a_queued_save_copies_what_the_save_wrote() {
    let mut r = song_edited_with_the_queue_held();
    another_save_holds_the_queue(&mut r);
    // the paste's destination has the record of the slot that was saved
    r.rec(COPY, b"SONG", L);
    r.hook_save(SONG);
    r.pass();
    r.hook_paste(COPY);
    r.pass();
    free_the_store(&mut r);
    assert_eq!(value_of(&r, &path(SONG, b"SONG")), b"c1");
    assert_eq!(value_of(&r, &path(COPY, b"SONG")), b"c1");
}

#[test]
fn a_clear_after_a_queued_save_leaves_no_file_for_the_slot() {
    let mut r = song_edited_with_the_queue_held();
    another_save_holds_the_queue(&mut r);
    r.hook_save(SONG);
    r.pass();
    r.f().recs.remove(&SONG);
    r.hook_clear(SONG);
    r.pass();
    free_the_store(&mut r);
    assert!(
        !r.fr().store.contains_key(&path(SONG, b"SONG")),
        "the saved file was cleared with the slot"
    );
}

/// Ten other projects, each with a file, are cleared in one pass.
fn clear_ten_slots(r: &mut Rig) {
    for s in 50..60u32 {
        r.f().store.insert(
            path(s, b"P"),
            file_bytes(s as u8, b"P", 100 + s, 1, &[(b"test/owner/k", b"v")]),
        );
        r.hook_clear(s);
    }
    r.pass();
}

fn assert_ten_cleared_and_song_saved(r: &Rig) {
    assert_eq!(value_of(r, &path(SONG, b"SONG")), b"c1");
    for s in 50..60u32 {
        assert!(!r.fr().store.contains_key(&path(s, b"P")), "slot {s}");
    }
    let of_p = archived(r)
        .iter()
        .filter(|p| p.starts_with(b"projects/archive/P-"))
        .count();
    assert_eq!(of_p, 10);
}

#[test]
fn a_queued_save_and_a_clear_of_ten_other_slots_both_happen() {
    let mut r = song_edited_with_the_queue_held();
    another_save_holds_the_queue(&mut r);
    r.hook_save(SONG);
    r.pass();
    clear_ten_slots(&mut r);
    free_the_store(&mut r);
    assert_ten_cleared_and_song_saved(&r);
}

#[test]
fn a_clear_of_ten_slots_on_a_free_card_behind_a_queued_save_loses_nothing() {
    let mut r = song_edited_with_the_queue_held();
    r.hook_save(SONG);
    r.pass();
    clear_ten_slots(&mut r);
    free_the_store(&mut r);
    assert_ten_cleared_and_song_saved(&r);
}

#[test]
fn a_full_queue_keeps_the_load_that_a_save_behind_it_belongs_to() {
    let mut r = song_edited_with_the_queue_held();
    another_save_holds_the_queue(&mut r);
    // the other project is loaded and saved, then events that do not merge fill the queue past its end
    r.live(b"OTHER", L_OTHER);
    r.hook_slot(OTHER);
    r.pass();
    r.hook_save(OTHER);
    r.pass();
    for at in 0..5 {
        if at % 2 == 0 {
            r.hook_clear(60 + at);
        } else {
            r.hook_save(30 + at);
        }
        r.pass();
    }
    free_the_store(&mut r);
    assert_eq!(value_of(&r, &path(OTHER, b"OTHER")), b"other");
}

#[test]
fn a_save_of_a_project_that_was_loaded_and_left_between_two_passes_writes_nothing() {
    let mut r = song_edited_with_the_queue_held();
    r.f().busy = false;
    r.settle();
    let before = r.f().store[&path(OTHER, b"OTHER")].clone();
    r.f().toasts.clear();
    // load OTHER, save it, load a third project, all before a pass; the live mirror still shows OTHER
    r.live(b"OTHER", L_OTHER);
    r.hook_save(OTHER);
    r.rec(30, b"THIRD", 0x55);
    r.live(b"THIRD", 0x55);
    r.hook_slot(30);
    r.live(b"OTHER", L_OTHER);
    r.settle();
    assert_eq!(r.f().store[&path(OTHER, b"OTHER")], before);
    assert_eq!(r.f().toasts, [TOAST_SAVE_FAILED]);
    assert_eq!(r.p.slot(), 30);
}
