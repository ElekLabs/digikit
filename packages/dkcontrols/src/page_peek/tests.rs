use super::*;
use crate::chord_walk::{assert_chords, PAGE_KEYS};
use crate::{Control, EventFlags};

fn ev(bits: u8) -> ControlEvent {
    ControlEvent::key(Control::Page(2), EventFlags::from_bits(bits))
}

const DOWN: u8 = EventFlags::DOWN;
const REPEAT: u8 = EventFlags::REPEAT;
const TAP: u8 = EventFlags::TAP;

#[test]
fn a_tap_after_its_own_press_cycles() {
    let mut p = PagePeek::new();
    assert_eq!(p.handle(true, &ev(DOWN)), PeekAction::None);
    assert_eq!(p.handle(true, &ev(TAP)), PeekAction::NextPage);
}

#[test]
fn a_tap_whose_press_was_another_key_does_not_cycle() {
    let mut p = PagePeek::new();
    // the page key was pressed while another page key's press armed nothing for it
    p.handle(false, &ev(DOWN));
    assert_eq!(p.handle(true, &ev(TAP)), PeekAction::None);
    // a release with no press seen at all
    assert_eq!(PagePeek::new().handle(true, &ev(TAP)), PeekAction::None);
}

#[test]
fn the_first_repeat_peeks_and_the_release_is_swallowed() {
    let mut p = PagePeek::new();
    p.handle(true, &ev(DOWN));
    assert_eq!(p.handle(true, &ev(DOWN | REPEAT)), PeekAction::PeekStart);
    assert!(p.peeking());
    assert_eq!(p.handle(true, &ev(DOWN | REPEAT)), PeekAction::None);
    // the release of a held key still carries tap: no page change
    assert_eq!(p.handle(true, &ev(TAP)), PeekAction::PeekEnd);
    assert!(!p.peeking());
    assert_eq!(p.handle(true, &ev(TAP)), PeekAction::None);
}

#[test]
fn a_release_without_tap_does_not_cycle() {
    let mut p = PagePeek::new();
    p.handle(true, &ev(DOWN));
    assert_eq!(p.handle(true, &ev(0)), PeekAction::None);
}

/// The owner feeds page keys only; the own key is armed and not peeking, so both chords apply.
#[test]
fn the_chords_are_the_events_it_acts_on() {
    assert_chords(PagePeek::CHORDS, PAGE_KEYS, |e| {
        let mut p = PagePeek::new();
        p.handle(true, &ev(EventFlags::DOWN));
        p.handle(true, e) != PeekAction::None
    });
}
