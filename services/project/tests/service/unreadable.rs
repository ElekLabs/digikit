//! A project file that cannot be read (too big, of a newer version, damaged): it is never written over.
use crate::load_reads::load_of_5_with_reads;
use crate::*;
use dkrt_sdk::logk::PROJECT_IGNORED;
use dkrt_sdk::{E_READ, E_SHA};
use dkrt_svc_project::dkp::{self, Ignore, AREA, TOAST_SAVE_FAILED};
use dkrt_svc_project::store_name;

/// The names a file of slot 3, `X`, stamp 7, has or gets: written out, as a user finds them.
const UNREAD: &[u8] = b"projects/archive/X-unread.dkp";
const UNREAD_OLD: &[u8] = b"projects/archive/OLD-unread.dkp";
const KEPT: &[u8] = b"projects/archive/X-00000007.dkp";

/// A file of slot 3, `X`, stamp 7, that this service cannot read but the store can hand out.
fn unreadable(what: &str) -> Vec<u8> {
    let mut b = file_bytes(3, b"X", 7, 1, &[(b"test/owner/k", b"theirs")]);
    if what == "newer" {
        b[4..6].copy_from_slice(&2u16.to_be_bytes());
        dkp::seal(&mut b, 1);
    } else {
        let n = b.len();
        b[n - 1] ^= 1;
    }
    b
}

fn too_big() -> Vec<u8> {
    let mut b = file_bytes(3, b"X", 7, 1, &[(b"test/owner/k", b"theirs")]);
    b.resize(AREA + 1, 0);
    b
}

/// The project of slot 3 loaded over `file`, with a setting to save.
fn loaded(file: &[u8]) -> Rig {
    let mut r = Rig::new();
    r.rec_live(3, b"X", 7);
    r.f().store.insert(path(3, b"X"), file.to_vec());
    r.load(3);
    assert_eq!(r.put(b"k", b"mine"), 0);
    r
}

/// Passes until the file of slot 3 left its place.
fn pass_until_moved(r: &mut Rig) {
    for _ in 0..50 {
        if r.f().ops.contains(&('d', path(3, b"X"))) {
            return;
        }
        r.pass();
    }
    panic!("the file was not moved");
}

fn save(r: &mut Rig) {
    r.hook_save(3);
    r.settle();
}

#[test]
fn a_load_of_an_unreadable_file_opens_the_project_without_data_and_says_so_once() {
    for (what, file, reason) in [
        ("newer", unreadable("newer"), Ignore::Version),
        ("damaged", unreadable("damaged"), Ignore::Format),
        ("too big", too_big(), Ignore::Format),
    ] {
        let mut r = loaded(&file);
        assert_eq!(r.p.slot(), 3, "{what}");
        assert_eq!(r.f().toasts, [reason as u32], "{what}");
        assert_eq!(r.f().count(PROJECT_IGNORED), 1, "{what}");
        assert_eq!(r.f().store[&path(3, b"X")], file, "{what}");
        assert!(r.f().ops.is_empty(), "{what}");
    }
}

#[test]
fn a_save_puts_an_unreadable_file_aside_and_then_writes_the_new_one() {
    for what in ["newer", "damaged"] {
        let file = unreadable(what);
        let mut r = loaded(&file);
        r.f().toasts.clear();
        save(&mut r);
        assert_eq!(
            r.f().ops,
            [
                ('w', UNREAD.to_vec()),
                ('d', path(3, b"X")),
                ('w', path(3, b"X"))
            ],
            "{what}"
        );
        assert_eq!(r.f().store[&UNREAD.to_vec()], file, "{what}");
        save(&mut r);
        assert!(r.f().toasts.is_empty(), "{what}: no message at a save");
        // the next load reads the new file, and no scan takes the one put aside for the slot's
        r.restart();
        r.f().firmware_slot = Some(3);
        r.settle();
        assert_eq!(r.get(b"k"), b"mine", "{what}");
        assert!(r.f().toasts.is_empty(), "{what}");
    }
}

#[test]
fn a_save_that_cannot_put_the_file_aside_leaves_it_and_is_refused() {
    // too big for the buffer; a store that takes no new file; no free archive name
    for (what, file) in [
        ("too big", too_big()),
        ("store", unreadable("newer")),
        ("full", unreadable("newer")),
    ] {
        let mut r = loaded(&file);
        r.f().toasts.clear();
        if what == "store" {
            r.f().fail_create = Some(dkrt_sdk::proto::E_FULL);
        }
        if what == "full" {
            for copy in 1..=store_name::ARCHIVE_COPIES_MAX {
                let taken = store_name::unread_path_copy(&n16(b"X"), copy);
                r.f()
                    .store
                    .insert(taken.as_bytes().to_vec(), vec![copy as u8]);
            }
        }
        save(&mut r);
        assert_eq!(r.f().store[&path(3, b"X")], file, "{what}");
        assert!(r.f().ops.is_empty(), "{what}");
        assert_eq!(r.f().toasts, [TOAST_SAVE_FAILED], "{what}");
    }
}

#[test]
fn a_power_cut_while_a_file_is_put_aside_or_the_new_one_written_loses_nothing() {
    let file = unreadable("newer");
    for cut_after_aside in [false, true] {
        let mut r = loaded(&file);
        r.hook_save(3);
        if cut_after_aside {
            pass_until_moved(&mut r);
        }
        r.f().cut_before_close = true;
        for _ in 0..5 {
            r.pass();
        }
        assert!(r.f().session.is_some(), "{cut_after_aside}");
        let kept = if cut_after_aside {
            UNREAD.to_vec()
        } else {
            path(3, b"X")
        };
        assert_eq!(r.f().store[&kept], file, "{cut_after_aside}");
    }
}

#[test]
fn a_clear_puts_an_unreadable_file_aside_and_leaves_one_that_is_too_big() {
    for (file, moved) in [(unreadable("newer"), true), (too_big(), false)] {
        let mut r = loaded(&file);
        r.hook_clear(3);
        r.settle();
        let kept = if moved {
            UNREAD.to_vec()
        } else {
            path(3, b"X")
        };
        assert_eq!(r.f().store[&kept], file, "{moved}");
        assert_eq!(r.f().store.len(), 1, "{moved}");
        let told = &r.f().toasts[1..];
        assert_eq!(told.contains(&TOAST_SAVE_FAILED), !moved, "{moved}");
    }
}

#[test]
fn a_paste_takes_an_unreadable_file_along_as_it_is() {
    let file = unreadable("newer");
    let old = unreadable("damaged");
    let mut r = Rig::new();
    r.f().store.insert(path(3, b"X"), file.clone());
    r.f().store.insert(path(50, b"OLD"), old.clone());
    r.rec(50, b"X", 7);
    r.hook_paste(50);
    r.settle();
    assert_eq!(r.f().store[&path(50, b"X")], file);
    assert_eq!(r.f().store[&path(3, b"X")], file, "the source stays");
    assert_eq!(r.f().store[&UNREAD_OLD.to_vec()], old);
    assert!(!r.f().store.contains_key(&path(50, b"OLD")));
}

#[test]
fn a_paste_over_a_file_that_cannot_be_put_aside_copies_nothing() {
    let old = too_big();
    let mut r = Rig::new();
    r.f().store.insert(
        path(2, b"SONG"),
        file_bytes(2, b"SONG", 0x42, 1, &[(b"test/owner/k", b"d")]),
    );
    r.f().store.insert(path(3, b"X"), old.clone());
    r.rec(3, b"SONG", 0x42);
    r.hook_paste(3);
    r.settle();
    assert_eq!(r.f().store[&path(3, b"X")], old);
    assert!(!r.f().store.contains_key(&path(3, b"SONG")));
    assert_eq!(r.f().toasts, [TOAST_SAVE_FAILED]);
}

/// A good file of slot 3 whose first read answers `E_SHA`: it loads as unreadable, and every later read gives it whole.
fn unreadable_once() -> (Rig, Vec<u8>) {
    let file = file_bytes(3, b"X", 7, 4, &[(b"test/owner/k", b"theirs")]);
    let mut r = Rig::new();
    r.rec_live(3, b"X", 7);
    r.f().store.insert(path(3, b"X"), file.clone());
    r.f()
        .read_script
        .insert(path(3, b"X"), [Some(E_SHA)].into_iter().collect());
    r.load(3);
    assert_eq!(r.f().toasts, [Ignore::Format as u32]);
    assert_eq!(r.put(b"k", b"mine"), 0);
    (r, file)
}

#[test]
fn a_read_error_is_tried_again_and_the_file_is_not_taken_for_unreadable() {
    let (mut r, _) = load_of_5_with_reads(&[Some(E_READ)]);
    assert!(r.f().toasts.is_empty(), "not ignored");
    settle_over(&mut r, 1);
    assert_eq!(r.get(b"k"), b"kept");
    assert!(r.f().toasts.is_empty() && r.f().ops.is_empty());
}

#[test]
fn a_read_error_that_stays_is_told_and_the_file_is_not_written_over() {
    let (mut r, file) = load_of_5_with_reads(&[Some(E_READ); 40]);
    settle_over(&mut r, 32);
    assert_eq!(r.p.slot(), -1);
    assert_eq!(r.f().toasts, [Ignore::Store as u32]);
    r.hook_save(5);
    r.settle();
    assert_eq!(r.f().store[&path(5, b"PROJ")], file);
    assert!(r.f().ops.is_empty());
}

#[test]
fn a_read_error_at_a_save_refuses_it() {
    let file = file_bytes(3, b"X", 7, 1, &[(b"test/owner/k", b"old")]);
    let mut r = loaded(&file);
    r.f()
        .read_script
        .insert(path(3, b"X"), [Some(E_READ); 40].into_iter().collect());
    save(&mut r);
    settle_over(&mut r, 32);
    assert_eq!(r.f().store[&path(3, b"X")], file);
    assert!(r.f().ops.is_empty());
    assert_eq!(r.f().toasts, [TOAST_SAVE_FAILED]);
}

#[test]
fn a_file_the_project_never_took_in_is_put_aside_before_it_is_written_over() {
    let (mut r, file) = unreadable_once();
    save(&mut r);
    assert_eq!(
        r.f().ops,
        [
            ('w', KEPT.to_vec()),
            ('d', path(3, b"X")),
            ('w', path(3, b"X"))
        ]
    );
    assert_eq!(r.f().store[KEPT], file);
    // the file it wrote is the project's own: the next save writes over it
    r.f().ops.clear();
    assert_eq!(r.put(b"k", b"again"), 0);
    save(&mut r);
    assert_eq!(r.f().ops, [('w', path(3, b"X"))]);
}

#[test]
fn a_power_cut_before_a_file_never_taken_in_is_written_over_keeps_it() {
    for cut_after_aside in [false, true] {
        let (mut r, file) = unreadable_once();
        r.hook_save(3);
        if cut_after_aside {
            pass_until_moved(&mut r);
        }
        r.f().cut_before_close = true;
        for _ in 0..5 {
            r.pass();
        }
        let kept = if cut_after_aside {
            KEPT.to_vec()
        } else {
            path(3, b"X")
        };
        assert_eq!(r.f().store[&kept], file, "{cut_after_aside}");
    }
}

#[test]
fn a_fifth_file_of_a_slot_that_the_scan_does_not_list_is_not_written_over() {
    let target = file_bytes(3, b"X", 7, 9, &[(b"test/owner/k", b"theirs")]);
    let mut r = Rig::new();
    r.rec_live(3, b"X", 7);
    // four files that the listing gives first
    for name in [b"A", b"B", b"C", b"D"] {
        r.f()
            .store
            .insert(path(3, name), file_bytes(3, name, 1, 1, &[]));
    }
    r.f().store.insert(path(3, b"X"), target.clone());
    r.load(3);
    assert_eq!(r.put(b"k", b"mine"), 0);
    save(&mut r);
    assert_eq!(r.f().store[KEPT], target);
    assert_ne!(r.f().store[&path(3, b"X")], target);
}

#[test]
fn a_file_never_taken_in_with_no_free_archive_name_refuses_the_save() {
    let (mut r, file) = unreadable_once();
    r.f().toasts.clear();
    for copy in 1..=store_name::ARCHIVE_COPIES_MAX {
        let taken = store_name::archive_path_copy(&n16(b"X"), 7, copy);
        r.f()
            .store
            .insert(taken.as_bytes().to_vec(), vec![copy as u8]);
    }
    save(&mut r);
    assert_eq!(r.f().store[&path(3, b"X")], file);
    assert!(r.f().ops.is_empty());
    assert_eq!(r.f().toasts, [TOAST_SAVE_FAILED]);
}
