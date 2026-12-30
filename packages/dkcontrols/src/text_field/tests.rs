use super::*;
use crate::chord_walk::{
    assert_a_release_without_tap_is_no_tap, assert_chords, assert_releases_have_their_press, ROLES,
};
use crate::EventFlags;

const DOWN: u8 = EventFlags::DOWN;
const FUNC: u8 = EventFlags::FUNC;
const TAP: u8 = EventFlags::TAP;

fn key(control: Control, bits: u8) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(bits))
}

#[test]
fn the_set_runs_letters_then_umlauts_digits_symbols_and_the_space() {
    use crate::CHAR_SET_A;
    assert_eq!(CHAR_SET_A[0], b'A');
    assert_eq!(CHAR_SET_A[25], b'Z');
    // finding 202: after Z come C5 C4 D6 (A-ring, A-umlaut, O-umlaut)
    assert_eq!(&CHAR_SET_A[26..29], &[0xC5, 0xC4, 0xD6]);
    assert_eq!(CHAR_SET_A[35], b'0');
    assert_eq!(*CHAR_SET_A.last().unwrap(), b' ');
}

#[test]
fn up_and_down_step_the_set_and_wrap_at_both_ends() {
    let mut f = TextField::<8>::new(b"Z", false);
    f.handle(&key(Control::Up, DOWN), 0);
    assert_eq!(f.text(), &[0xC5]);
    let mut f = TextField::<8>::new(b"A", false);
    f.handle(&key(Control::Down, DOWN), 0);
    // below A is the blank, the end of the set
    assert_eq!(f.text(), b" ");
    let mut f = TextField::<8>::new(b" ", false);
    f.handle(&key(Control::Up, DOWN), 0);
    assert_eq!(f.text(), b"A");
    f.handle(&key(Control::Up, DOWN | EventFlags::REPEAT), 0);
    assert_eq!(f.text(), b"B");
}

#[test]
fn the_cursor_clamps_to_the_text_and_the_field() {
    let mut f = TextField::<4>::new(b"AB", false);
    f.handle(&key(Control::Left, DOWN), 0);
    assert_eq!(f.cursor(), 0);
    for _ in 0..9 {
        f.handle(&key(Control::Right, DOWN), 0);
    }
    // one past the text, so a character can be added
    assert_eq!(f.cursor(), 2);
    f.handle(&key(Control::Up, DOWN), 0);
    assert_eq!(f.text(), b"ABA");
    let mut full = TextField::<3>::new(b"ABC", false);
    for _ in 0..9 {
        full.handle(&key(Control::Right, DOWN), 0);
    }
    assert_eq!(full.cursor(), 2);
}

#[test]
fn yes_trims_and_calls_done_only_for_text_unless_empty_is_allowed() {
    let mut f = TextField::<8>::new(b"AB  ", false);
    assert_eq!(
        f.handle(&key(Control::Yes, TAP), 0),
        TextAction::Finished { call_done: true }
    );
    assert_eq!(f.text(), b"AB");
    let mut e = TextField::<8>::new(b"   ", false);
    assert_eq!(
        e.handle(&key(Control::Yes, TAP), 0),
        TextAction::Finished { call_done: false }
    );
    let mut e = TextField::<8>::new(b"", true);
    assert_eq!(
        e.handle(&key(Control::Yes, TAP), 0),
        TextAction::Finished { call_done: true }
    );
}

#[test]
fn no_cancels_on_a_tap() {
    let mut f = TextField::<8>::new(b"AB", false);
    assert_eq!(f.handle(&key(Control::No, DOWN), 0), TextAction::Ignored);
    assert_eq!(f.handle(&key(Control::No, TAP), 0), TextAction::Cancelled);
}

#[test]
fn func_yes_inserts_a_blank_and_func_no_deletes() {
    let mut f = TextField::<8>::new(b"AB", false);
    f.handle(&key(Control::Right, DOWN), 0);
    f.handle(&key(Control::Yes, TAP | FUNC), 0);
    assert_eq!(f.text(), b"A B");
    f.handle(&key(Control::No, DOWN | FUNC), 0);
    assert_eq!(f.text(), b"AB");
    // delete also on a repeat
    f.handle(&key(Control::No, DOWN | FUNC | EventFlags::REPEAT), 0);
    assert_eq!(f.text(), b"A");
}

#[test]
fn settings_makes_a_random_name_from_the_seed_alone() {
    let mut a = TextField::<8>::new(b"X", false);
    let mut b = TextField::<8>::new(b"Y", false);
    assert_eq!(
        a.handle(&key(Control::Settings, TAP), 7),
        TextAction::Edited
    );
    b.handle(&key(Control::Settings, TAP), 7);
    assert_eq!(a.text(), b.text());
    assert!((4..=8).contains(&a.text().len()));
    assert!(a.text().iter().all(|c| c.is_ascii_uppercase()));
    let mut c = TextField::<8>::new(b"X", false);
    c.handle(&key(Control::Settings, TAP), 8);
    assert_ne!(a.text(), c.text());
    // never longer than the field
    let mut small = TextField::<3>::new(b"", false);
    small.handle(&key(Control::Settings, TAP), 7);
    assert_eq!(small.text().len(), 3);
}

#[test]
fn func_down_opens_the_picker() {
    let mut f = TextField::<8>::new(b"A", false);
    assert_eq!(
        f.handle(&key(Control::Func, DOWN), 0),
        TextAction::OpenPicker
    );
}

/// A named field with the cursor inside it, so every chord applies.
#[test]
fn the_chords_are_the_events_it_acts_on() {
    assert_chords(TextField::<8>::CHORDS, ROLES, |e| {
        TextField::<8>::new(b"AB", false).handle(e, 7) != TextAction::Unhandled
    });
}

#[test]
fn every_release_in_the_chords_has_its_press_taken_and_a_release_without_tap_is_no_tap() {
    assert_releases_have_their_press(TextField::<8>::CHORDS, ROLES, |e| {
        TextField::<8>::new(b"AB", false).handle(e, 7) != TextAction::Unhandled
    });
    assert_a_release_without_tap_is_no_tap(ROLES, |e| {
        !matches!(
            TextField::<8>::new(b"AB", false).handle(e, 7),
            TextAction::Unhandled | TextAction::Ignored
        )
    });
}
