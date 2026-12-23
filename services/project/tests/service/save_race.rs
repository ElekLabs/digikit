//! A save is a fact of the moment of the stock save's exit (docs/design/digikit-project.md section 9, "Save order"): the slot, the live stamp, the name and the clock are those of the
//! exit, and the image written is the one of the project that was current then, whatever the user loaded since and whatever held the queue.
use crate::*;
use dkrt_sdk::logk::{PROJECT_LOADED, PROJECT_SAVED};
use dkrt_svc_project::dkp;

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

/// `SONG` is loaded from its file and edited while a busy store holds the queue: the bridge write is refused and waits for its retry.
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

/// The user saves `SONG` and loads `OTHER` before the service wrote: the store is free again after that.
fn save_then_load_other(r: &mut Rig) {
    r.hook_save(SONG);
    r.pass();
    r.live(b"OTHER", L_OTHER);
    r.hook_slot(OTHER);
    r.pass();
    r.f().busy = false;
    r.f().now += 5000;
    r.settle();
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
    r.f().busy = false;
    r.f().now += 5000;
    r.settle();
    let saved = r.f().last(PROJECT_SAVED);
    assert_eq!(saved[4], r.f().now - exit);
    assert_eq!(value_of(&r, &path(SONG, b"SONG")), b"c2");
}
