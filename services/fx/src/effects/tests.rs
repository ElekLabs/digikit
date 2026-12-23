use super::fixture::{effect, empty};
use super::*;

fn owner(rec: usize) -> ModuleOwner {
    ModuleOwner::of_record(rec).unwrap()
}

/// The owner is made in place from zero bytes: they must be the free rows.
#[test]
fn all_zero_bytes_are_free_rows() {
    let rows = empty();
    assert!(rows.iter().all(|(_, row)| *row == Row::Free));
    assert_eq!(rows.held(), 0);
}

#[test]
fn a_claim_takes_the_lowest_free_rows_below_the_limit_in_order() {
    let mut e = empty();
    let a = e.claim(owner(1), 2, MAX_FX);
    assert_eq!(a.iter().collect::<std::vec::Vec<_>>(), [0, 1]);
    // the rows of the next module start where the first ended, and stop at the image's limit
    let b = e.claim(owner(2), 3, 3);
    assert_eq!(b.iter().collect::<std::vec::Vec<_>>(), [2]);
    assert_eq!(e.free_below(MAX_FX), MAX_FX - 3);
    assert_eq!(e.of_module(owner(1)), a);
    assert_eq!(e.of_module(owner(2)), b);
}

#[test]
fn an_effect_is_placed_only_in_a_row_its_module_claimed() {
    let mut e = empty();
    e.claim(owner(1), 1, MAX_FX);
    let other = effect(2, b"m2", 1, 1, false);
    assert!(!e.place(0, other), "another module's effect");
    assert!(!e.place(1, effect(1, b"m1", 1, 1, false)), "a free row");
    let mine = effect(1, b"m1", 1, 1, false);
    assert!(e.place(0, mine));
    assert_eq!(e.effect(0), Some(&mine));
    assert!(!e.place(0, mine), "a loaded row is not placed again");
}

#[test]
fn unloading_an_effect_leaves_its_row_claimed_and_is_safe_to_repeat() {
    let mut e = empty();
    e.claim(owner(1), 2, MAX_FX);
    let mine = effect(1, b"m1", 1, 1, true);
    assert!(e.place(1, mine));
    assert!(e.is_send(1));
    assert!(e.unload(1));
    assert!(!e.unload(1));
    assert!(!e.unload(0), "a claimed row had no effect");
    assert_eq!(*e.row(1), Row::Claimed { module: owner(1) });
    assert!(!e.is_send(1));
}

#[test]
fn a_release_frees_every_row_of_the_module_and_only_those() {
    let mut e = empty();
    e.claim(owner(1), 2, MAX_FX);
    e.claim(owner(2), 1, MAX_FX);
    assert!(e.place(0, effect(1, b"m1", 1, 1, false)));
    assert!(e.unload(0));
    e.release(owner(1));
    assert!(e.of_module(owner(1)).is_empty());
    assert_eq!(*e.row(2), Row::Claimed { module: owner(2) });
    e.release(owner(1));
    assert_eq!(e.held(), 1);
}

#[test]
fn a_row_past_the_table_is_free() {
    let mut e = empty();
    assert_eq!(*e.row(MAX_FX), Row::Free);
    assert!(!e.place(MAX_FX, effect(1, b"m1", 1, 1, false)));
    assert!(!e.unload(MAX_FX));
}

/// A loaded row is not a row to release: the loader unloads first, so a release that meets one is a fault in debug builds and leaves the row alone otherwise.
#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "unloaded before it is released")
)]
fn releasing_a_loaded_row_is_refused() {
    let mut e = empty();
    e.claim(owner(1), 1, MAX_FX);
    let mine = effect(1, b"m1", 1, 1, false);
    assert!(e.place(0, mine));
    e.release(owner(1));
    assert_eq!(*e.row(0), Row::Loaded(mine));
}

/// The settings keys are `fx/route/<module id>` and `fx/send/<module id>`; the id is copied up to its length.
#[test]
fn settings_keys_carry_the_module_id() {
    let id = ModuleId::of_bytes(b"fx/gain-x");
    let mut buf = [0u8; KEY_MAX];
    let n = id.key(b"fx/send/", &mut buf);
    assert_eq!(&buf[..n], b"fx/send/fx/gain-x");
}
