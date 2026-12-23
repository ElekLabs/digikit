use super::*;
use crate::image::WORDS;
use crate::knobs::fake_part::{Kits, VecWindow, GAIN, WIDE};
use crate::knobs::part_bytes::Foreign;
use std::vec::Vec;

const ROOM: usize = 16 * 1024;
const NONE: [Option<Identity>; MAX_FX] = [None; MAX_FX];

fn placed(ids: &[Identity]) -> [Option<Identity>; MAX_FX] {
    let mut p = NONE;
    for (i, id) in ids.iter().enumerate() {
        p[i] = Some(*id);
    }
    p
}

/// A new session of the device with `bytes` as the project's part and `ids` placed in rows 0, 1, ...
fn boot(bytes: &[u8], ids: &[Identity]) -> (RowValues, Kits, VecWindow) {
    let (mut rv, mut k, w) = (RowValues::new(), Kits::new(), VecWindow::new(bytes, ROOM));
    rv.installed(&w, &mut k, &placed(ids)).unwrap();
    (rv, k, w)
}

fn save(rv: &RowValues, k: &Kits, w: &mut VecWindow) -> Vec<u8> {
    assert_eq!(rv.collect(w, k), Ok([None; MAX_FX]), "room");
    w.bytes.clone()
}

/// A project with GAIN turned in kits 0 and 77, saved.
fn saved_project() -> Vec<u8> {
    let (rv, mut k, mut w) = boot(&[], &[GAIN]);
    k.turn(0, 0, 0, 0x6400);
    k.turn(77, 0, 7, 0x1200);
    save(&rv, &k, &mut w)
}

#[test]
fn an_install_gives_a_placed_effect_its_saved_values_in_every_kit_and_the_defaults_elsewhere() {
    let (_rv, k, _w) = boot(&saved_project(), &[GAIN]);
    assert_eq!((k.row(0, 0)[0], k.row(77, 0)[7]), (0x6400, 0x1200));
    assert_eq!(k.row(5, 0), GAIN.defaults);
    assert_eq!(k.row(128, 0), GAIN.defaults, "the scratch kit too");
}

#[test]
fn power_on_with_the_service_attaching_after_the_kits_were_made_gives_the_saved_values() {
    let (mut rv, mut k) = (RowValues::new(), Kits::new());
    for kit in 0..ALL_KITS {
        k.0[kit][0] = GAIN.defaults;
    }
    rv.installed(
        &VecWindow::new(&saved_project(), ROOM),
        &mut k,
        &placed(&[GAIN]),
    )
    .unwrap();
    assert_eq!((k.row(0, 0)[0], k.row(77, 0)[7]), (0x6400, 0x1200));
}

#[test]
fn an_effect_arriving_after_the_install_gets_its_saved_values() {
    let (mut rv, mut k, mut w) = boot(&saved_project(), &[]);
    assert_eq!(rv.arrive(&mut w, &mut k, 0, GAIN), [None, None]);
    assert_eq!((k.row(0, 0)[0], k.row(77, 0)[7]), (0x6400, 0x1200));
    assert_eq!(k.row(5, 0), GAIN.defaults);
}

#[test]
fn a_save_with_the_effect_absent_keeps_its_values() {
    let bytes = saved_project();
    let (rv, k, mut w) = boot(&bytes, &[]);
    assert_eq!(save(&rv, &k, &mut w), bytes);
}

#[test]
fn a_kit_copy_carries_the_values_and_both_kits_are_saved() {
    let (rv, mut k, mut w) = boot(&[], &[GAIN]);
    k.turn(0, 0, 0, 0x6400);
    k.copy(0, 9);
    let (_r, k2, _w) = boot(&save(&rv, &k, &mut w), &[GAIN]);
    assert_eq!((k2.row(0, 0)[0], k2.row(9, 0)[0]), (0x6400, 0x6400));
}

#[test]
fn another_effect_in_the_row_gets_its_own_values_and_the_first_returns_with_its_own() {
    let (mut rv, mut k, mut w) = boot(&[], &[GAIN]);
    k.turn(3, 0, 0, 0x5000);
    rv.leave(0);
    rv.arrive(&mut w, &mut k, 0, WIDE);
    assert_eq!(
        k.row(3, 0),
        WIDE.defaults,
        "not the outgoing effect's values"
    );
    let (_r, k2, _w) = boot(&save(&rv, &k, &mut w), &[GAIN]);
    assert_eq!(k2.row(3, 0)[0], 0x5000);
}

#[test]
fn a_project_opened_with_a_different_effect_on_the_card_keeps_the_first_effects_values() {
    let (rv, k, mut w) = boot(&saved_project(), &[WIDE]);
    assert_eq!(k.row(0, 0), WIDE.defaults);
    let (_r, k2, _w) = boot(&save(&rv, &k, &mut w), &[GAIN]);
    assert_eq!((k2.row(0, 0)[0], k2.row(77, 0)[7]), (0x6400, 0x1200));
}

#[test]
fn a_row_that_holds_the_effect_of_the_next_project_does_not_leak_its_values_into_it() {
    let (mut rv, mut k, mut w) = boot(&[], &[GAIN]);
    k.turn(0, 0, 0, 0x7777);
    rv.leave(0);
    let other = saved_project();
    w.bytes = other.clone();
    rv.installed(&w, &mut k, &NONE).unwrap();
    assert_eq!(
        save(&rv, &k, &mut w),
        other,
        "the parked values of the earlier project are not written into this one"
    );
}

#[test]
fn the_values_of_an_effect_are_in_one_place_when_it_arrives_in_another_row() {
    let (mut rv, mut k, mut w) = boot(&[], &[GAIN]);
    k.turn(4, 0, 0, 0x4444);
    rv.leave(0);
    rv.arrive(&mut w, &mut k, 1, GAIN);
    assert_eq!(rv.key(0), None);
    assert_eq!(k.row(4, 1)[0], 0x4444, "its parked values come with it");
}

#[test]
fn every_step_repeated_changes_nothing() {
    let bytes = saved_project();
    let (mut rv, mut k, mut w) = boot(&bytes, &[GAIN]);
    let once = save(&rv, &k, &mut w);
    rv.installed(&w, &mut k, &placed(&[GAIN])).unwrap();
    rv.installed(&w, &mut k, &placed(&[GAIN])).unwrap();
    rv.arrive(&mut w, &mut k, 0, GAIN);
    assert_eq!(save(&rv, &k, &mut w), once);
    assert_eq!(save(&rv, &k, &mut w), once);
    rv.leave(0);
    rv.leave(0);
    rv.arrive(&mut w, &mut k, 0, GAIN);
    assert_eq!(save(&rv, &k, &mut w), once);
}

#[test]
fn a_kit_cleared_while_its_effect_is_absent_stays_cleared_when_the_effect_returns() {
    let (mut rv, mut k, mut w) = boot(&saved_project(), &[GAIN]);
    rv.leave(0);
    k.0[0][0] = GAIN.defaults; // the init hook gave the row its defaults
    rv.arrive(&mut w, &mut k, 0, GAIN);
    assert_eq!(k.row(0, 0), GAIN.defaults);
    assert_eq!(k.row(77, 0)[7], 0x1200);
}

#[test]
fn a_kit_copied_while_its_effect_is_absent_carries_the_parked_values() {
    let (mut rv, mut k, mut w) = boot(&saved_project(), &[GAIN]);
    rv.leave(0);
    k.copy(0, 9);
    rv.arrive(&mut w, &mut k, 0, GAIN);
    assert_eq!(k.row(9, 0)[0], 0x6400);
}

#[test]
fn reload_kit_restores_the_saved_values_and_not_the_edited_ones() {
    let (rv, mut k, w) = boot(&saved_project(), &[GAIN]);
    k.turn(0, 0, 0, 0x0100);
    rv.reloaded(&w, &mut k, 0);
    assert_eq!(k.row(0, 0)[0], 0x6400);
    rv.reloaded(&w, &mut k, 5);
    assert_eq!(
        k.row(5, 0),
        GAIN.defaults,
        "a kit with no saved values gets the entry's defaults"
    );
    k.turn(128, 0, 0, 0x0100);
    rv.reloaded(&w, &mut k, 128);
    assert_eq!(
        k.row(128, 0)[0],
        0x0100,
        "the scratch kit is left to the init hook"
    );
}

#[test]
fn a_module_update_that_changes_the_defaults_does_not_change_a_saved_kit() {
    let updated = Identity {
        key: GAIN.key,
        nknob: 7,
        defaults: [0x1000, 0, 0, 0, 0, 0, 0, 0x2000],
    };
    let (_rv, k, _w) = boot(&saved_project(), &[updated]);
    assert_eq!(k.row(5, 0), GAIN.defaults);
    assert_eq!(k.row(0, 0)[0], 0x6400);
}

#[test]
fn a_paste_then_undo_gives_the_kit_the_saved_values_and_the_next_save_stores_them() {
    let (rv, mut k, mut w) = boot(&saved_project(), &[GAIN]);
    k.turn(77, 0, 7, 0x3333); // an edit since the load, not saved
    k.copy(0, 77); // paste: the whole kit, our words included
    assert_eq!(k.row(77, 0)[0], 0x6400);
    rv.reloaded(&w, &mut k, 77); // undo: the stock loader runs in place
    assert_eq!(
        k.row(77, 0)[7],
        0x1200,
        "the saved image's value; the edit since the load is lost"
    );
    assert_eq!(
        k.row(77, 0)[0],
        GAIN.defaults[0],
        "not the pasted kit's value"
    );
    let (_r, k2, _w) = boot(&save(&rv, &k, &mut w), &[GAIN]);
    assert_eq!(
        (k2.row(77, 0)[0], k2.row(77, 0)[7]),
        (GAIN.defaults[0], 0x1200)
    );
    assert_eq!(k2.row(0, 0)[0], 0x6400);
}

#[test]
fn a_save_between_the_edit_and_the_undo_keeps_the_edit() {
    let (rv, mut k, mut w) = boot(&saved_project(), &[GAIN]);
    k.turn(77, 0, 7, 0x3333);
    save(&rv, &k, &mut w);
    k.copy(0, 77);
    rv.reloaded(&w, &mut k, 77);
    assert_eq!(k.row(77, 0)[7], 0x3333);
}

#[test]
fn undo_after_another_effect_took_the_row_gives_that_effects_values() {
    let (mut rv, mut k, mut w) = boot(&[], &[GAIN]);
    k.turn(3, 0, 0, 0x5000);
    rv.leave(0);
    rv.arrive(&mut w, &mut k, 0, WIDE);
    rv.reloaded(&w, &mut k, 3);
    assert_eq!(k.row(3, 0), WIDE.defaults, "never GAIN's");
}

fn fully_edited(rows: usize, keys: &[u32]) -> (RowValues, Kits) {
    let (mut rv, mut k) = (RowValues::new(), Kits::new());
    let mut w = VecWindow::new(&[], ROOM);
    for (row, key) in keys.iter().enumerate().take(rows) {
        rv.arrive(
            &mut w,
            &mut k,
            row,
            Identity {
                key: *key,
                nknob: 7,
                defaults: [0; WORDS],
            },
        );
        for kit in 0..PROJECT_KITS {
            for word in 0..WORDS {
                k.turn(kit, row, word, 0x100 + word as u16);
            }
        }
    }
    (rv, k)
}

#[test]
fn placed_effects_all_edited_in_every_kit_fit_the_reserve_of_three_rows() {
    let (rv, k) = fully_edited(3, &[1, 2, 3]);
    let mut w = VecWindow::new(&[], 6979);
    assert_eq!(rv.collect(&mut w, &k), Ok([None; MAX_FX]));
    assert_eq!(w.bytes.len(), 6979);
}

#[test]
fn next_to_three_placed_effects_one_fully_edited_absent_effect_fits_and_a_second_does_not() {
    let (mut rv, mut k) = fully_edited(3, &[1, 2, 3]);
    let mut w = VecWindow::new(&[], 11264);
    // effect 3 leaves for 4: 3 is absent, 4 placed
    rv.arrive(
        &mut w,
        &mut k,
        2,
        Identity {
            key: 4,
            nknob: 7,
            defaults: [0; WORDS],
        },
    );
    for kit in 0..PROJECT_KITS {
        for word in 0..WORDS {
            k.turn(kit, 2, word, 0x100 + word as u16);
        }
    }
    assert_eq!(rv.collect(&mut w, &k), Ok([None; MAX_FX]));
    let saved = w.bytes.clone();
    rv.arrive(
        &mut w,
        &mut k,
        1,
        Identity {
            key: 5,
            nknob: 7,
            defaults: [0; WORDS],
        },
    );
    for kit in 0..PROJECT_KITS {
        for word in 0..WORDS {
            k.turn(kit, 1, word, 0x999 + word as u16);
        }
    }
    let mut unsaved = [None; MAX_FX];
    unsaved[1] = Some(NotKept {
        key: 5,
        why: Refusal::Full,
    });
    assert_eq!(rv.collect(&mut w, &k), Ok(unsaved));
    assert_eq!(
        w.bytes.len(),
        saved.len(),
        "refused: the part keeps its last bytes"
    );
}

#[test]
fn an_effect_that_does_not_fit_when_it_leaves_is_named_and_the_saved_bytes_bring_it_back() {
    let saved = saved_project();
    let (mut rv, mut k, mut w) = boot(&saved, &[GAIN]);
    for kit in 0..PROJECT_KITS {
        k.turn(kit, 0, 0, 0x1000 + kit as u16);
    }
    w.cap = saved.len();
    let dropped = rv.arrive(&mut w, &mut k, 0, WIDE);
    assert_eq!(
        dropped,
        [
            Some(NotKept {
                key: GAIN.key,
                why: Refusal::Full
            }),
            None
        ]
    );
    assert_eq!(w.bytes, saved);
    let (_r, k2, _w) = boot(&w.bytes, &[GAIN]);
    assert_eq!((k2.row(0, 0)[0], k2.row(77, 0)[7]), (0x6400, 0x1200));
}

#[test]
fn bytes_of_another_version_or_malformed_are_never_changed_and_give_defaults() {
    for bytes in [std::vec![2u8, 1, 2, 3], std::vec![1u8, 0, 0]] {
        let (mut rv, mut k, mut w) = (RowValues::new(), Kits::new(), VecWindow::new(&bytes, ROOM));
        assert_eq!(rv.installed(&w, &mut k, &placed(&[GAIN])), Err(Foreign));
        assert_eq!(k.row(0, 0), GAIN.defaults);
        k.turn(0, 0, 0, 0x6400);
        assert_eq!(rv.collect(&mut w, &k), Err(Foreign));
        assert_eq!(w.bytes, bytes);
    }
}

fn without_the_missing_words(k: &mut Kits, id: &Identity) {
    // the real kit array reads 0 for a word the effect does not have
    for kit in 0..ALL_KITS {
        for w in (0..WORDS).filter(|w| !id.has(*w)) {
            k.0[kit][0][w] = 0;
        }
    }
}

#[test]
fn a_knob_that_an_update_removes_keeps_its_values_and_defaults_and_comes_back_with_them() {
    let full = Identity {
        key: 9,
        nknob: 7,
        defaults: [1, 2, 3, 4, 5, 6, 7, 8],
    };
    let small = Identity { nknob: 4, ..full };
    let (rv, mut k, mut w) = boot(&[], &[full]);
    k.turn(3, 0, 5, 0x1234);
    k.turn(3, 0, 0, 0x2222);
    let saved = save(&rv, &k, &mut w);

    let (rv2, mut k2, mut w2) = boot(&saved, &[small]);
    without_the_missing_words(&mut k2, &small);
    assert_eq!(save(&rv2, &k2, &mut w2), saved, "the save changes nothing");

    k2.turn(3, 0, 0, 0x3333);
    let edited = save(&rv2, &k2, &mut w2);
    let (_r, k3, _w) = boot(&edited, &[full]);
    assert_eq!(k3.row(3, 0)[5], 0x1234, "the same knob back again");
    assert_eq!(k3.row(3, 0)[0], 0x3333);
    assert_eq!(k3.row(4, 0)[5], 6, "its default is the saved one");
}

#[test]
fn a_knob_that_an_update_adds_gets_the_effects_default_and_the_entry_learns_it() {
    let small = Identity {
        key: 9,
        nknob: 4,
        defaults: [1, 2, 3, 4, 5, 6, 7, 8],
    };
    let full = Identity {
        nknob: 7,
        defaults: [1, 2, 3, 4, 50, 60, 70, 80],
        ..small
    };
    let (rv, mut k, mut w) = boot(&[], &[small]);
    k.turn(1, 0, 0, 0x2222);
    let saved = save(&rv, &k, &mut w);

    let (rv2, k2, mut w2) = boot(&saved, &[full]);
    assert_eq!((k2.row(1, 0)[5], k2.row(1, 0)[0]), (60, 0x2222));
    assert_eq!(k2.row(1, 0)[7], 8, "MIX is old: it keeps its saved default");
    let again = save(&rv2, &k2, &mut w2);
    assert_ne!(again, saved);
    assert_eq!(save(&rv2, &k2, &mut w2), again, "repeated");
    let (_r, k3, _w) = boot(&again, &[full]);
    assert_eq!(k3.row(2, 0)[5], 60);
}

#[test]
fn a_placed_effect_gets_an_entry_with_no_kit_listed_and_a_parked_one_that_nobody_turned_none() {
    let (rv, k, mut w) = boot(&[], &[GAIN]);
    let bytes = save(&rv, &k, &mut w);
    assert_eq!(bytes.len(), 23);
    let updated = Identity {
        defaults: [0x1000, 0, 0, 0, 0, 0, 0, 0x2000],
        ..GAIN
    };
    let (_r, k2, _w) = boot(&bytes, &[updated]);
    assert_eq!(
        k2.row(5, 0),
        GAIN.defaults,
        "the project keeps its defaults"
    );

    let (mut rv, k, mut w) = boot(&[], &[GAIN]);
    rv.leave(0);
    assert_eq!(save(&rv, &k, &mut w), Vec::<u8>::new());
}

#[test]
fn a_save_that_does_not_fit_everything_writes_what_fits_and_names_the_rest() {
    let (mut rv, mut k) = fully_edited(2, &[1, 2]);
    let mut w = VecWindow::new(&[], 1 + 2326 + 22);
    rv.arrive(
        &mut w,
        &mut k,
        2,
        Identity {
            key: 3,
            nknob: 7,
            defaults: [0; WORDS],
        },
    );
    let mut unsaved = [None; MAX_FX];
    unsaved[1] = Some(NotKept {
        key: 2,
        why: Refusal::Full,
    });
    assert_eq!(rv.collect(&mut w, &k), Ok(unsaved));
    let part = PartBytes::parse(&w.bytes).unwrap();
    assert!(part.find(1).1.is_some() && part.find(2).1.is_none() && part.find(3).1.is_some());
}

#[test]
fn an_effect_placed_in_two_rows_holds_the_lower_one() {
    let (rv, mut k, mut w) = boot(&[], &[GAIN, GAIN]);
    assert_eq!((rv.key(0), rv.key(1)), (Some(GAIN.key), None));
    k.turn(0, 0, 0, 0x6400);
    assert_eq!(rv.collect(&mut w, &k), Ok([None; MAX_FX]));
    assert_eq!(
        PartBytes::parse(&w.bytes)
            .unwrap()
            .find(GAIN.key)
            .1
            .unwrap()
            .kits()
            .count(),
        1
    );
}

/// A window that refuses a growing call leaves the part as it was and names the effect; every call a save makes is tried in turn (a call that shrinks the part is never refused).
#[test]
fn a_window_that_refuses_at_any_call_leaves_the_part_whole() {
    let saved = saved_project();
    for keeps in [false, true] {
        // `keeps`: the effect has fewer knobs than the entry knows, so the old entry stays behind the new one while it is filled
        let id = if keeps {
            Identity { nknob: 3, ..GAIN }
        } else {
            GAIN
        };
        let (rv, mut k, mut w) = boot(&saved, &[id]);
        k.turn(5, 0, 0, 0x1234);
        let mut calls = 0;
        for at in 0..3 {
            let mut refusing = VecWindow::new(&saved, ROOM);
            refusing.refuse_at = Some(at);
            let r = rv.collect(&mut refusing, &k);
            if refusing.calls <= at || r == Ok([None; MAX_FX]) {
                // the call `at` does not exist or shrinks: nothing was refused
                assert_eq!(r, Ok([None; MAX_FX]));
                continue;
            }
            calls += 1;
            assert_eq!(
                refusing.bytes, saved,
                "refused at call {at}: the part is whole"
            );
            let named = r.unwrap()[0].expect("named");
            assert_eq!(named.why, Refusal::Full);
        }
        assert!(calls >= 1, "the first call is refusable");
        assert_eq!(rv.collect(&mut w, &k), Ok([None; MAX_FX]));
    }
}
