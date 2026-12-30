//! Stock renames of the current and of other projects.
use crate::*;
use dkrt_svc_project::dkp::{self};
use dkrt_svc_project::{ST_DIRTY, ST_FILE};

#[test]
fn a_stock_rename_writes_the_new_name_first_and_removes_the_old_file_after() {
    let mut r = Rig::new();
    r.rec_live(12, b"OLD", 9);
    r.f().store.insert(
        path(12, b"OLD"),
        file_bytes(12, b"OLD", 9, 4, &[(b"test/owner/k", b"v")]),
    );
    r.load(12);
    // the stock rename keeps the stamp
    r.rec_live(12, b"NEW", 9);
    r.hook_save(12);
    r.settle();
    assert_eq!(
        r.f().ops,
        [('w', path(12, b"NEW")), ('d', path(12, b"OLD"))]
    );
    let h = dkp::check(&r.f().store[&path(12, b"NEW")], DEV).unwrap();
    assert_eq!(
        (h.counter, &h.name[..h.name_len as usize]),
        (5, &b"NEW"[..])
    );
    assert_eq!(r.f().store.len(), 1);
    assert_eq!(r.get(b"k"), b"v");
}

#[test]
fn a_rename_of_the_current_project_with_a_new_stamp_replaces_the_bound_file_unarchived() {
    let mut r = Rig::new();
    r.rec_live(1, b"A", 9);
    r.f().store.insert(
        path(1, b"A"),
        file_bytes(1, b"A", 9, 4, &[(b"test/owner/k", b"v")]),
    );
    r.load(1);
    // the stock rename of the current project gives it a new name and a new stamp
    r.rec_live(1, b"B", 77);
    r.hook_save(1);
    r.settle();
    assert_eq!(r.f().ops, [('w', path(1, b"B")), ('d', path(1, b"A"))]);
    let h = dkp::check(&r.f().store[&path(1, b"B")], DEV).unwrap();
    assert_eq!((h.stamp, h.counter), (77, 5));
    assert!(archived(&r).is_empty(), "{:?}", archived(&r));
    assert_eq!(r.f().store.len(), 1);
    assert_eq!(r.get(b"k"), b"v");
}

#[test]
fn a_file_of_the_slot_with_another_stamp_that_was_not_bound_is_still_archived() {
    let mut r = Rig::new();
    r.rec_live(1, b"A", 9);
    r.f().store.insert(
        path(1, b"A"),
        file_bytes(1, b"A", 9, 4, &[(b"test/owner/k", b"v")]),
    );
    r.load(1);
    let stale = file_bytes(1, b"C", 5, 2, &[(b"test/owner/k", b"c")]);
    r.f().store.insert(path(1, b"C"), stale.clone());
    r.hook_save(1);
    r.put(b"k", b"w");
    r.settle();
    assert_eq!(r.f().store[&archive(b"C", 5)], stale);
    assert!(!r.f().store.contains_key(&path(1, b"C")));
    assert!(r.f().store.contains_key(&path(1, b"A")));
}

#[test]
fn a_cut_between_the_new_name_and_the_removal_leaves_two_files_and_the_higher_counter_wins() {
    let mut r = Rig::new();
    r.rec_live(12, b"NEW", 9);
    r.f().store.insert(
        path(12, b"OLD"),
        file_bytes(12, b"OLD", 9, 4, &[(b"test/owner/k", b"old")]),
    );
    r.f().store.insert(
        path(12, b"NEW"),
        file_bytes(12, b"NEW", 9, 5, &[(b"test/owner/k", b"new")]),
    );
    r.load(12);
    assert_eq!(r.get(b"k"), b"new");
    assert_eq!(
        r.f().ops,
        [('d', path(12, b"OLD"))],
        "the loser is removed, a superseded copy of the same project"
    );
    assert!(r.f().toasts.is_empty());
    // the same with the old name at the higher counter: it wins and the other is removed
    let mut r = Rig::new();
    r.rec_live(12, b"NEW", 9);
    r.f().store.insert(
        path(12, b"OLD"),
        file_bytes(12, b"OLD", 9, 8, &[(b"test/owner/k", b"old")]),
    );
    r.f().store.insert(
        path(12, b"NEW"),
        file_bytes(12, b"NEW", 9, 5, &[(b"test/owner/k", b"new")]),
    );
    r.load(12);
    assert_eq!(r.get(b"k"), b"old");
    assert_eq!(r.f().ops, [('d', path(12, b"NEW"))]);
    assert_eq!(dkp::head_of(&r.f().store[&path(12, b"OLD")]).counter, 8);
    assert_eq!(r.f().store.len(), 1);
}

#[test]
fn a_load_keeps_the_name_of_the_file_and_the_next_save_writes_the_new_name() {
    // a load matches the slot and the stamp, never the name: no write at the load
    let mut r = Rig::new();
    r.rec_live(12, b"NEW", 9);
    r.f().store.insert(
        path(12, b"OLD"),
        file_bytes(12, b"OLD", 9, 2, &[(b"test/owner/k", b"v")]),
    );
    r.load(12);
    assert_eq!(r.get(b"k"), b"v");
    assert!(r.f().ops.is_empty());
    assert!(r.f().toasts.is_empty());
    r.hook_save(12);
    r.settle();
    assert_eq!(
        r.f().ops,
        [('w', path(12, b"NEW")), ('d', path(12, b"OLD"))]
    );
    assert_eq!(r.f().store.len(), 1);
}

#[test]
fn a_failed_delete_of_the_old_copy_leaves_the_project_unsaved_and_the_next_save_writes_and_deletes()
{
    let mut r = Rig::new();
    r.rec_live(12, b"OLD", 9);
    r.f().store.insert(
        path(12, b"OLD"),
        file_bytes(12, b"OLD", 9, 4, &[(b"test/owner/k", b"v")]),
    );
    r.load(12);
    r.put(b"k", b"w");
    r.rec_live(12, b"NEW", 9);
    r.f().fail_delete = Some(dkrt_sdk::proto::E_WRITE);
    r.hook_save(12);
    r.settle();
    // the new file is on the card, but the job failed as one: the project is still unsaved
    assert_eq!(r.f().ops, [('w', path(12, b"NEW"))]);
    assert_ne!(r.p.status() & ST_DIRTY, 0);
    assert_eq!(r.f().store.len(), 2);
    assert_eq!(r.f().toasts.len(), 1, "the user is told");
    // the next save writes the project again and removes the old copy
    r.f().fail_delete = None;
    r.hook_save(12);
    r.settle();
    assert_eq!(
        r.f().ops,
        [
            ('w', path(12, b"NEW")),
            ('w', path(12, b"NEW")),
            ('d', path(12, b"OLD"))
        ]
    );
    assert_eq!(r.f().store.len(), 1);
    let h = dkp::check(&r.f().store[&path(12, b"NEW")], DEV).unwrap();
    assert_eq!(h.counter, 6);
    assert_eq!(r.p.status(), ST_FILE);
}

#[test]
fn a_rename_with_a_new_stamp_whose_delete_fails_is_saved_again_and_the_old_file_goes_unarchived() {
    let mut r = Rig::new();
    r.rec_live(1, b"A", 9);
    r.f().store.insert(
        path(1, b"A"),
        file_bytes(1, b"A", 9, 4, &[(b"test/owner/k", b"v")]),
    );
    r.load(1);
    r.rec_live(1, b"B", 77);
    r.f().fail_delete = Some(dkrt_sdk::proto::E_WRITE);
    r.hook_save(1);
    r.settle();
    assert!(r.f().store.contains_key(&path(1, b"A")));
    r.f().fail_delete = None;
    r.hook_save(1);
    r.settle();
    assert!(
        !r.f().store.contains_key(&path(1, b"A")),
        "the old file is removed"
    );
    assert!(archived(&r).is_empty(), "{:?}", archived(&r));
    assert_eq!(r.f().store.len(), 1);
    assert_eq!(r.get(b"k"), b"v");
}

#[test]
fn a_save_after_a_rename_writes_the_new_name_while_the_mirror_still_holds_the_old_one() {
    let mut r = Rig::new();
    r.rec(1, b"OLD", 9);
    r.live(b"OLD", 77);
    r.f().store.insert(
        path(1, b"OLD"),
        file_bytes(1, b"OLD", 9, 4, &[(b"test/owner/k", b"v")]),
    );
    r.load(1);
    r.rename_current(1, b"NEW");
    r.hook_save(1);
    r.settle();
    assert_eq!(r.f().ops, [('w', path(1, b"NEW")), ('d', path(1, b"OLD"))]);
}

#[test]
fn a_save_as_after_a_rename_writes_the_new_name_into_the_other_slot() {
    let mut r = Rig::new();
    r.rec(1, b"OLD", 9);
    r.live(b"OLD", 77);
    r.load(1);
    r.put(b"k", b"v");
    r.rename_current(1, b"NEW");
    r.hook_save(5);
    r.settle();
    assert!(
        r.f().store.contains_key(&path(5, b"NEW")),
        "{:?}",
        r.f().ops
    );
}

#[test]
fn a_save_as_over_an_occupied_slot_takes_the_live_name_not_the_slots_old_record() {
    let mut r = Rig::new();
    r.rec(5, b"OTHER", 3);
    r.f().store.insert(
        path(5, b"OTHER"),
        file_bytes(5, b"OTHER", 3, 1, &[(b"test/owner/k", b"o")]),
    );
    r.rec(1, b"MINE", 9);
    r.live(b"MINE", 77);
    r.load(1);
    r.put(b"k", b"v");
    // at the save's exit the list still holds the old project of slot 5
    r.hook_save(5);
    r.settle();
    assert!(
        r.f().store.contains_key(&path(5, b"MINE")),
        "{:?}",
        r.f().ops
    );
    assert!(!r.f().store.contains_key(&path(5, b"OTHER")));
}

/// The live project's name is a string: the bytes after its end are left over from a longer name (seen on the Syntakt).
#[test]
fn a_save_takes_the_live_name_up_to_its_end() {
    let mut r = Rig::new();
    r.rec(1, b"PRESETS", 9);
    r.live(b"PRESETS\x000412F", 9);
    r.load(1);
    r.put(b"k", b"v");
    r.hook_save(1);
    r.settle();
    assert_eq!(r.f().ops, [('w', path(1, b"PRESETS"))]);
}
