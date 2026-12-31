//! A project file that cannot be read (too big, of a newer version, damaged): it is never written over.
use crate::*;
use dkrt_sdk::logk::PROJECT_IGNORED;
use dkrt_svc_project::dkp::{self, Ignore, AREA, TOAST_SAVE_FAILED};
use dkrt_svc_project::store_name;

fn unread(name: &[u8], copy: u32) -> Vec<u8> {
    store_name::unread_path_copy(&n16(name), copy)
        .as_bytes()
        .to_vec()
}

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
                ('w', unread(b"X", 1)),
                ('d', path(3, b"X")),
                ('w', path(3, b"X"))
            ],
            "{what}"
        );
        assert_eq!(r.f().store[&unread(b"X", 1)], file, "{what}");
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
                r.f().store.insert(unread(b"X", copy), vec![copy as u8]);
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
            while !r.f().ops.contains(&('d', path(3, b"X"))) {
                r.pass();
            }
        }
        r.f().cut_before_close = true;
        for _ in 0..5 {
            r.pass();
        }
        assert!(r.f().session.is_some(), "{cut_after_aside}");
        let kept = if cut_after_aside {
            unread(b"X", 1)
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
            unread(b"X", 1)
        } else {
            path(3, b"X")
        };
        assert_eq!(r.f().store[&kept], file, "{moved}");
        assert_eq!(r.f().store.len(), 1, "{moved}");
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
    assert_eq!(r.f().store[&unread(b"OLD", 1)], old);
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
}
