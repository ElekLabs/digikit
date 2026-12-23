//! Save order (docs/design/digikit-project.md section 9, "Save order" and "Snapshot moment"): a file of the card never holds an edit the user did not save. The stock save is the
//! only moment the card learns that content became saved; the service writes after its exit, with no wait for the firmware's list, and a load writes the saved content once more
//! under the live stamp the load gave (the bridge), so a power cut between the stock save and our write finds the previous saved values.
//!
//! The states are the rows of the design's table: `C0` is the content of the file that was loaded, `C1` and `C2` the contents of the next saves. A cut is a restart over the same card
//! with the firmware's record of the slot as the stock save left it; the value of `k` after the restart is what the user gets.
use crate::repeat::power_cut;
use crate::*;
use dkrt_sdk::logk::{PROJECT_IGNORED, PROJECT_LOADED, PROJECT_SAVED};
use dkrt_svc_project::dkp;
use dkrt_svc_project::store_name;

pub(crate) const SLOT: u32 = 12;
/// The stamp of the file on the card, and of the slot's record until the stock save.
pub(crate) const T: u32 = 0x9;
/// The live stamp the load gave.
pub(crate) const L: u32 = 0x4d;
/// The live stamp after the power cycle.
pub(crate) const L2: u32 = 0x99;

pub(crate) fn bpath(slot: u32, name: &[u8]) -> Vec<u8> {
    store_name::bridge_path(slot, &n16(name))
        .as_bytes()
        .to_vec()
}

pub(crate) fn data(v: &[u8]) -> Vec<(&'static [u8], Vec<u8>)> {
    vec![(&b"test/owner/k"[..], v.to_vec())]
}

pub(crate) fn file(stamp: u32, counter: u32, v: &[u8]) -> Vec<u8> {
    let d = data(v);
    file_bytes(
        SLOT as u8,
        b"SONG",
        stamp,
        counter,
        &[(d[0].0, d[0].1.as_slice())],
    )
}

pub(crate) fn head(r: &Rig, p: &[u8]) -> dkp::Head {
    dkp::check(&r.fr().store[p], DEV).unwrap()
}

/// Slot 12 holds `SONG` with the file `T` / `C0` at counter 3; the user loads it (the stock load gave the live stamp `L`) and the service settles: the bridge is written.
pub(crate) fn loaded() -> Rig {
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    r.live(b"SONG", L);
    r.load(SLOT);
    r
}

/// What the stock save leaves in the firmware's list once it refreshed: the slot has the live stamp.
pub(crate) fn stock_saved(r: &mut Rig, stamp: u32) {
    r.rec(SLOT, b"SONG", stamp);
}

/// The power is cut and comes back; the firmware makes a new live stamp, and the user's slot is current again. The value of `k` is what the project then holds.
pub(crate) fn restart(r: &mut Rig) -> Option<Vec<u8>> {
    r.live(b"SONG", L2);
    power_cut(r, Some(SLOT));
    let mut out = [0u8; 64];
    let n = r.p.scope_get(OWNER, b"k", &mut out);
    (n >= 0).then(|| out[..n as usize].to_vec())
}

pub(crate) fn value_of(r: &Rig, p: &[u8]) -> Vec<u8> {
    let mut image = vec![0u8; dkp::AREA];
    let bytes = &r.fr().store[p];
    image[..bytes.len()].copy_from_slice(bytes);
    let mut out = [0u8; 64];
    let n = dkp::get(&image, OWNER, b"k", &mut out);
    out[..n as usize].to_vec()
}

#[test]
fn a_load_writes_the_saved_content_once_more_under_the_live_stamp_after_the_load_pass() {
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    r.live(b"SONG", L);
    r.hook_slot(SLOT);
    // the load pass reads one file and writes none
    while r.f().count(PROJECT_LOADED) == 0 {
        r.pass();
    }
    assert!(r.f().ops.is_empty(), "the load pass wrote: {:?}", r.f().ops);
    r.settle();
    assert_eq!(r.f().ops, [('w', bpath(SLOT, b"SONG"))]);
    // the saved content, not the image: a put since the load is not in the copy
    assert_eq!(value_of(&r, &bpath(SLOT, b"SONG")), b"c0");
    let h = head(&r, &bpath(SLOT, b"SONG"));
    assert_eq!((h.slot, h.stamp), (SLOT as u8, L));
    // the file the load read is untouched
    assert_eq!(head(&r, &path(SLOT, b"SONG")).stamp, T);
    assert_eq!(r.fr().store.len(), 2);
}

#[test]
fn the_copy_holds_the_saved_content_when_the_image_changed_before_it_was_written() {
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    r.live(b"SONG", L);
    r.hook_slot(SLOT);
    while r.f().count(PROJECT_LOADED) == 0 {
        r.pass();
    }
    r.put(b"k", b"edit");
    r.settle();
    assert_eq!(value_of(&r, &bpath(SLOT, b"SONG")), b"c0");
    assert_eq!(r.get(b"k"), b"edit");
}

#[test]
fn no_copy_without_a_file_or_when_the_live_stamp_is_the_files() {
    // a stock project has no file: nothing to bridge
    let mut r = Rig::new();
    r.rec(SLOT, b"SONG", T);
    r.live(b"SONG", L);
    r.load(SLOT);
    assert!(r.fr().store.is_empty());
    // the live stamp did not change: the file matches already
    let mut r = Rig::new();
    r.rec_live(SLOT, b"SONG", T);
    r.f().store.insert(path(SLOT, b"SONG"), file(T, 3, b"c0"));
    r.load(SLOT);
    assert!(r.f().ops.is_empty());
}

#[test]
fn a_load_that_is_repeated_leaves_the_same_files() {
    let mut r = loaded();
    let once = r.fr().store.clone();
    // the same slot again is no load; another project and back is one
    r.hook_slot(SLOT);
    r.settle();
    assert_eq!(r.fr().store, once);
    r.rec(5, b"OTHER", 0x20);
    r.load(5);
    r.load(SLOT);
    assert_eq!(r.fr().store, once);
}

#[test]
fn a_save_writes_at_once_with_no_wait_for_the_firmwares_list_and_removes_the_copy() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    // the firmware's list still says `T` for the slot: the stock save refreshes it seconds later
    r.f().ops.clear();
    r.hook_save(SLOT);
    r.pass();
    r.pass();
    r.settle();
    assert_eq!(
        r.f().ops,
        [('w', path(SLOT, b"SONG")), ('d', bpath(SLOT, b"SONG"))]
    );
    let h = head(&r, &path(SLOT, b"SONG"));
    assert_eq!(
        (h.stamp, h.counter),
        (L, 4),
        "the live stamp, above the older files"
    );
    assert_eq!(value_of(&r, &path(SLOT, b"SONG")), b"c1");
    assert_eq!(r.fr().store.len(), 1);
    assert_eq!(r.p.status(), dkrt_svc_project::ST_FILE);
}

#[test]
fn the_time_from_the_save_exit_to_the_finished_file_is_the_last_field_of_saved() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.pass();
    r.f().now += 40;
    r.settle();
    let saved = r.f().last(PROJECT_SAVED);
    assert_eq!(saved[0], SLOT);
    assert_eq!(saved[4], 40);
}

// ---- loaded, edits unsaved: card `S0`, file `T` / `C0`, copy `L` / `C0` ----------------------------------------------------------------

#[test]
fn loaded_a_cut_before_the_stock_save_ended_gives_the_loaded_values() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    // no hook: the stock save did not return; the record still has T
    assert_eq!(restart(&mut r), Some(b"c0".to_vec()));
}

#[test]
fn loaded_a_cut_after_the_stock_save_before_our_write_gives_the_previous_saved_values() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    stock_saved(&mut r, L);
    // the hook's record is gone with the RAM; the copy matches the new record
    assert_eq!(restart(&mut r), Some(b"c0".to_vec()));
    // the restart took the copy as the file (it was the one that matched) and wrote its own copy under the new live stamp: one file of each name, both whole
    assert_eq!(head(&r, &path(SLOT, b"SONG")).stamp, L);
    assert_eq!(head(&r, &bpath(SLOT, b"SONG")).stamp, L2);
}

#[test]
fn loaded_a_cut_during_our_write_leaves_the_copy_whole_and_matching() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.f().cut_before_close = true;
    for _ in 0..6 {
        r.pass();
    }
    assert!(r.f().session.is_some(), "the write is open");
    stock_saved(&mut r, L);
    assert_eq!(restart(&mut r), Some(b"c0".to_vec()));
    for bytes in r.fr().store.values() {
        assert!(dkp::check(bytes, DEV).is_ok());
    }
}

#[test]
fn loaded_a_cut_after_our_write_before_the_clean_up_gives_the_saved_values_and_keeps_one_match() {
    let mut r = loaded();
    let copy = r.fr().store[&bpath(SLOT, b"SONG")].clone();
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.settle();
    stock_saved(&mut r, L);
    // the removal of the copy did not happen
    r.f().store.insert(bpath(SLOT, b"SONG"), copy);
    assert_eq!(
        restart(&mut r),
        Some(b"c1".to_vec()),
        "the higher counter wins"
    );
    assert_eq!(value_of(&r, &path(SLOT, b"SONG")), b"c1");
}

#[test]
fn loaded_a_cut_after_the_clean_up_gives_the_saved_values() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.settle();
    stock_saved(&mut r, L);
    assert_eq!(restart(&mut r), Some(b"c1".to_vec()));
}

#[test]
fn loaded_a_failed_save_leaves_the_files_as_they_were_and_the_edits_in_ram() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    let before = r.fr().store.clone();
    // the stock save failed or was refused: the exit hook records nothing
    r.settle();
    assert_eq!(r.fr().store, before);
    assert_eq!(r.get(b"k"), b"c1");
    assert_eq!(restart(&mut r), Some(b"c0".to_vec()));
}

#[test]
fn loaded_a_failed_write_of_ours_leaves_the_files_and_the_next_save_writes() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    let before = r.fr().store.clone();
    r.f().fail_create = Some(dkrt_sdk::proto::E_WRITE);
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(r.fr().store, before);
    r.f().fail_create = None;
    r.hook_save(SLOT);
    r.settle();
    stock_saved(&mut r, L);
    assert_eq!(restart(&mut r), Some(b"c1".to_vec()));
}

#[test]
fn loaded_a_reload_takes_the_file_of_the_record_and_writes_a_new_copy() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.live(b"SONG", L2);
    r.rec(5, b"OTHER", 0x20);
    r.load(5);
    r.load(SLOT);
    assert_eq!(r.get(b"k"), b"c0");
    assert_eq!(head(&r, &bpath(SLOT, b"SONG")).stamp, L2);
}

// ---- saved once after the load: file `L` / `C1` -----------------------------------------------------------------------------------------

#[test]
fn saved_once_the_cuts_of_the_next_save_give_the_last_saved_values() {
    // saved again, the stamp unchanged: the file matches the record all along
    let saved = || {
        let mut r = loaded();
        r.put(b"k", b"c1");
        r.hook_save(SLOT);
        r.settle();
        stock_saved(&mut r, L);
        r.put(b"k", b"c2");
        r
    };
    // before the stock save ended, and after it before our write: `S2` + `C1`
    assert_eq!(restart(&mut saved()), Some(b"c1".to_vec()));
    // during our write
    let mut r = saved();
    r.hook_save(SLOT);
    r.f().cut_before_close = true;
    for _ in 0..6 {
        r.pass();
    }
    assert_eq!(restart(&mut r), Some(b"c1".to_vec()));
    // after our write
    let mut r = saved();
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(restart(&mut r), Some(b"c2".to_vec()));
    // a failed save writes nothing
    let mut r = saved();
    let before = r.fr().store.clone();
    r.settle();
    assert_eq!(r.fr().store, before);
    // a save of a project nobody changed writes nothing
    let mut r = saved();
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.settle();
    let commits = r.fr().commits;
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(r.fr().commits, commits);
}

#[test]
fn saved_once_a_reload_gives_the_saved_values_and_a_new_copy() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.settle();
    stock_saved(&mut r, L);
    assert_eq!(restart(&mut r), Some(b"c1".to_vec()));
    assert_eq!(r.fr().store.len(), 2);
    assert_eq!(head(&r, &bpath(SLOT, b"SONG")).stamp, L2);
}

// ---- New, save-as ---------------------------------------------------------------------------------------------------------------------

#[test]
fn new_the_first_save_has_no_earlier_file_and_a_project_without_data_gets_none() {
    // New gives a live stamp that no file carries; the first save is the setter with the slot and the save of it
    let mut r = Rig::new();
    r.live(b"NEW PROJECT", 0x421f);
    r.rec(5, b"OTHER", 0x20);
    r.load(5);
    r.live(b"SONG", 0x5555);
    r.rec(SLOT, b"SONG", 0x5555);
    r.hook_slot(SLOT);
    r.hook_save(SLOT);
    r.settle();
    assert!(r.fr().store.is_empty(), "no data, no file");
    assert_eq!(restart(&mut r), None);
}

#[test]
fn save_as_leaves_the_first_slots_file_and_has_none_for_the_second_until_our_write() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    let first = r.fr().store.clone();
    let first_file = path(SLOT, b"SONG");
    // the user saves as slot 30: the stamp stays, the slot has it
    r.rec(30, b"SONG", L);
    r.hook_slot(30);
    r.hook_save(30);
    r.settle();
    // the first slot's file is as it was and its bridge is gone: the project left the slot; the new slot has its file
    assert_eq!(r.fr().store[&first_file], first[&first_file]);
    assert!(!r.fr().store.contains_key(&bpath(SLOT, b"SONG")));
    assert_eq!(head(&r, &path(30, b"SONG")).stamp, L);
    assert_eq!(value_of(&r, &path(30, b"SONG")), b"c1");
    // a cut before our write: slot 30 has no file
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.rec(30, b"SONG", L);
    r.hook_slot(30);
    power_cut(&mut r, Some(30));
    assert!(!r.fr().store.keys().any(|p| p.starts_with(b"projects/031-")));
}

// ---- clear, rename, paste with a copy on the card ----------------------------------------------------------------------------------------

#[test]
fn a_clear_removes_the_copy_and_archives_the_file() {
    let mut r = loaded();
    r.rec(SLOT, b"NEW PROJECT", T);
    r.hook_clear(SLOT);
    r.settle();
    assert!(!r.fr().store.contains_key(&bpath(SLOT, b"SONG")));
    assert!(!r.fr().store.contains_key(&path(SLOT, b"SONG")));
    let archived: Vec<_> = r
        .fr()
        .store
        .keys()
        .filter(|p| p.starts_with(b"projects/archive/"))
        .collect();
    assert_eq!(archived.len(), 1, "the copy is not archived: {archived:?}");
}

#[test]
fn a_stock_rename_writes_the_new_name_and_removes_the_old_files_and_the_copy() {
    let mut r = loaded();
    r.live(b"RENAMED", L);
    r.rec(SLOT, b"RENAMED", L);
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(
        r.fr().store.len(),
        1,
        "{:?}",
        r.fr().store.keys().collect::<Vec<_>>()
    );
    assert_eq!(value_of(&r, &path(SLOT, b"RENAMED")), b"c0");
    assert!(r.fr().store.contains_key(&path(SLOT, b"RENAMED")));
    assert!(archived_files(&r).is_empty());
}

pub(crate) fn archived_files(r: &Rig) -> Vec<Vec<u8>> {
    r.fr()
        .store
        .keys()
        .filter(|p| p.starts_with(b"projects/archive/"))
        .cloned()
        .collect()
}

#[test]
fn a_paste_copies_the_file_and_never_the_copy() {
    let mut r = loaded();
    r.rec(50, b"SONG", T);
    r.hook_paste(50);
    r.settle();
    let pasted = head(&r, &path(50, b"SONG"));
    assert_eq!((pasted.slot, pasted.stamp), (50, T));
    assert_eq!(value_of(&r, &path(50, b"SONG")), b"c0");
}

#[test]
fn a_copy_that_matches_nothing_is_removed_with_the_next_save_and_not_archived() {
    // the user loaded the project twice without a save: the copy of the first load carries a stamp that is gone
    let mut r = loaded();
    r.live(b"SONG", L2);
    r.rec(5, b"OTHER", 0x20);
    r.load(5);
    r.f().store.insert(
        bpath(SLOT, b"SONG"),
        file_bytes(SLOT as u8, b"SONG", 0x1111, 1, &[(b"test/owner/k", b"c0")]),
    );
    r.load(SLOT);
    r.put(b"k", b"c1");
    r.hook_save(SLOT);
    r.settle();
    assert!(archived_files(&r).is_empty(), "{:?}", archived_files(&r));
    assert_eq!(r.fr().store.len(), 1);
}

#[test]
fn a_save_with_no_live_record_writes_nothing_and_is_logged() {
    let mut r = loaded();
    r.put(b"k", b"c1");
    r.live_gone();
    r.hook_save(SLOT);
    r.settle();
    assert_eq!(
        r.f().last(PROJECT_IGNORED)[1],
        dkp::Ignore::SaveNoRecord as u32
    );
}
