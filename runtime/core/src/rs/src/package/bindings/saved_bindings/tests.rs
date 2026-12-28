use super::*;
use crate::package::bindings::declared_action::DeclaredAction;
use std::vec::Vec;

const A: ItemId = ItemId(0x0102_0304);
const B: ItemId = ItemId(0x0a0b_0c0d);

/// The action `item` of a module that declares it with one key.
fn one_key(item: ItemId) -> DeclaredAction {
    DeclaredAction { item, group: false }
}

fn of(value: &[u8]) -> SavedBindings {
    let mut saved = SavedBindings::new();
    saved
        .load(|buf| {
            buf[..value.len()].copy_from_slice(value);
            Ok::<_, ()>(value.len())
        })
        .unwrap();
    saved
}

/// `saved` with `choice`, when every action is one the module has.
fn with(mut saved: SavedBindings, action: ItemId, choice: Choice) -> Option<SavedBindings> {
    saved.set(action, choice, |_| true).ok().map(|_| saved)
}

fn without(mut saved: SavedBindings, action: ItemId) -> SavedBindings {
    saved.take_out(action, SourceKind::KEY);
    saved
}

fn keys(code: [u8; 4]) -> Choice {
    Choice::Keys(Source::new(SourceKind::KEY, code))
}

fn choices(saved: &SavedBindings, action: ItemId) -> Vec<Choice> {
    let mut at = 1;
    core::iter::from_fn(|| saved.next_of(&mut at, one_key(action), SourceKind::KEY)).collect()
}

#[test]
fn a_choice_is_written_as_one_entry_and_read_back() {
    let saved = with(SavedBindings::new(), A, keys([0, 16, 0, 22])).unwrap();
    let saved = with(saved, B, Choice::Default(SourceKind::KEY)).unwrap();
    assert_eq!(
        saved.bytes(),
        [
            1, //
            10, 1, 2, 3, 4, 1, 0, 0, 16, 0, 22, //
            10, 10, 11, 12, 13, 1, 1, 0, 0, 0, 0,
        ]
    );
    let read = of(saved.bytes());
    assert_eq!(read.unreadable(), None);
    assert_eq!(choices(&read, A), [keys([0, 16, 0, 22])]);
    assert_eq!(choices(&read, B), [Choice::Default(SourceKind::KEY)]);
    assert!(read
        .next_source(&mut 1, one_key(B), SourceKind::KEY)
        .is_none());
    assert!(!read.decides(one_key(A), SourceKind::CC));
}

#[test]
fn an_action_may_have_several_entries_and_a_new_choice_replaces_all_of_them() {
    let two = of(&[
        1, 10, 1, 2, 3, 4, 1, 0, 0, 16, 0, 22, 10, 1, 2, 3, 4, 1, 0, 0, 17, 0, 23,
    ]);
    assert_eq!(
        choices(&two, A),
        [keys([0, 16, 0, 22]), keys([0, 17, 0, 23])]
    );
    let one = with(two, A, keys([0, 18, 0, 24])).unwrap();
    assert_eq!(choices(&one, A), [keys([0, 18, 0, 24])]);
    assert!(
        one.holds(one_key(A), keys([0, 18, 0, 24])) && !two.holds(one_key(A), keys([0, 16, 0, 22]))
    );
    assert_eq!(without(one, A).bytes(), [1]);
}

/// What this runtime cannot read stays in the value byte for byte: a kind or a state it does not know, a longer entry, and another kind's choice for the same action.
#[test]
fn entries_that_are_not_ours_are_kept_on_a_write() {
    let foreign: [&[u8]; 4] = [
        &[10, 1, 2, 3, 4, 9, 0, 1, 2, 3, 4],
        &[10, 1, 2, 3, 4, 1, 7, 1, 2, 3, 4],
        &[11, 1, 2, 3, 4, 1, 0, 1, 2, 3, 4, 5],
        &[10, 1, 2, 3, 4, 2, 0, 0, 20, 0, 0],
    ];
    let mut value = std::vec![1u8];
    for entry in foreign {
        value.extend_from_slice(entry);
    }
    let saved = of(&value);
    assert_eq!(saved.unreadable(), None);
    assert!(choices(&saved, A).is_empty());
    let next = with(saved, A, keys([0, 16, 0, 22])).unwrap();
    assert_eq!(&next.bytes()[..value.len()], &value[..]);
    assert_eq!(without(next, A).bytes(), &value[..]);
}

#[test]
fn a_value_of_another_version_is_newer_and_a_broken_one_damaged() {
    for (value, why) in [
        (&[2u8][..], Unreadable::Newer),
        (&[0, 10], Unreadable::Newer),
        (&[], Unreadable::Damaged),
        // a length past the end, a length too short, and a cut entry
        (&[1, 10, 1, 2], Unreadable::Damaged),
        (&[1, 9, 1, 2, 3, 4, 1, 0, 0, 0, 0], Unreadable::Damaged),
        (
            &[1, 10, 1, 2, 3, 4, 1, 0, 0, 16, 0, 22, 10],
            Unreadable::Damaged,
        ),
        (&[1, 0], Unreadable::Damaged),
    ] {
        let saved = of(value);
        assert_eq!(saved.unreadable(), Some(why), "{value:?}");
        assert!(choices(&saved, A).is_empty(), "{value:?}");
        assert_eq!(saved.bytes(), value);
    }
    let mut long = full();
    long.too_long();
    assert_eq!(long.unreadable(), Some(Unreadable::Newer));
    assert!(choices(&long, ItemId(0)).is_empty());
}

#[test]
fn a_full_value_refuses_another_action_and_still_takes_a_change_of_one_it_has() {
    let full = full();
    assert_eq!(full.bytes().len(), VALUE_MAX);
    assert!(with(full, A, keys([0, 16, 0, 22])).is_none());
    assert!(with(full, ItemId(3), keys([0, 17, 0, 23])).is_some());
}

#[test]
fn an_entry_of_an_action_that_is_gone_stays_until_its_room_is_needed() {
    let mut saved = full();
    let gone = |a: ItemId| a.0 != 2 && a.0 != 5;
    // room is not needed: both stay
    assert!(matches!(
        saved.set(ItemId(3), keys([0, 17, 0, 23]), gone),
        Ok(None)
    ));
    assert!(matches!(
        saved.set(A, keys([0, 16, 0, 22]), gone),
        Ok(Some(ItemId(2)))
    ));
    assert!(
        saved.decides(one_key(ItemId(5)), SourceKind::KEY)
            && !saved.decides(one_key(ItemId(2)), SourceKind::KEY)
    );
    assert!(saved.decides(one_key(A), SourceKind::KEY));
    assert_eq!(saved.bytes().len(), VALUE_MAX);
}

/// One entry for each of as many actions as a value holds, the ids 0 up.
fn full() -> SavedBindings {
    let mut saved = SavedBindings::new();
    for i in 0..limits::SHORTCUT_BINDINGS as u32 {
        saved = with(saved, ItemId(i), keys([0, 16, 0, 22])).unwrap();
    }
    saved
}

/// An entry with a number that names no key (0x0110 is not key 16) is no choice: the action reads as without it, and a new choice replaces it.
#[test]
fn an_entry_whose_keys_are_none_is_no_choice_and_gives_way_to_a_new_one() {
    for code in [[0, 16, 0x01, 0x10], [0x01, 0x10, 0, 22], [0, 0, 0, 22]] {
        let mut value = std::vec![1, 10, 1, 2, 3, 4, 1, 0];
        value.extend(code);
        let saved = of(&value);
        assert_eq!(saved.unreadable(), None);
        assert!(!saved.decides(one_key(A), SourceKind::KEY), "{code:?}");
        assert!(saved
            .next_source(&mut 1, one_key(A), SourceKind::KEY)
            .is_none());
        let saved = with(saved, A, keys([0, 16, 0, 22])).unwrap();
        assert_eq!(saved.bytes(), [1, 10, 1, 2, 3, 4, 1, 0, 0, 16, 0, 22]);
    }
}
