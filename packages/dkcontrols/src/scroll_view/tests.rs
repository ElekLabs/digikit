use super::*;
use crate::chord_walk::{
    assert_a_release_without_tap_is_no_tap, assert_chords, assert_releases_have_their_press, ROLES,
};
use crate::EventFlags;

const DOWN: u8 = EventFlags::DOWN;

fn view(count: usize, fit: usize) -> ScrollView {
    let mut v = ScrollView::new();
    v.set_content(count, fit);
    v
}

fn press(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(DOWN))
}

fn func_press(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(DOWN | EventFlags::FUNC))
}

fn tap(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::TAP))
}

fn level(counts: i32) -> ControlEvent {
    ControlEvent::turn(Control::Level, counts, false, false)
}

#[test]
fn the_first_press_moves_the_page_and_it_stops_at_both_ends() {
    let mut v = view(9, 5);
    assert_eq!(v.handle(0, &press(Control::Up)), ScrollAction::Consumed);
    assert_eq!(v.handle(0, &press(Control::Down)), ScrollAction::Moved);
    assert_eq!(v.top(), 1);
    for _ in 0..10 {
        v.handle(0, &press(Control::Down));
    }
    assert_eq!(v.top(), 4, "the last row rests at the bottom");
    assert_eq!(v.visible(), 4..9);
    assert_eq!(v.handle(0, &press(Control::Down)), ScrollAction::Consumed);
    for _ in 0..10 {
        v.handle(0, &press(Control::Up));
    }
    assert_eq!(v.top(), 0);
}

#[test]
fn content_that_fits_never_scrolls() {
    for count in [0, 3, 5] {
        let mut v = view(count, 5);
        assert_eq!(v.handle(0, &press(Control::Down)), ScrollAction::Consumed);
        assert_eq!(v.handle(0, &level(100)), ScrollAction::Consumed);
        assert_eq!(v.top(), 0);
        assert_eq!(v.visible(), 0..count);
    }
}

#[test]
fn func_moves_a_screen_and_stops_at_the_end() {
    let mut v = view(14, 5);
    v.handle(0, &func_press(Control::Down));
    assert_eq!(v.top(), 5);
    v.handle(0, &func_press(Control::Down));
    assert_eq!(v.top(), 9, "a last short page rests on the end");
    v.handle(0, &func_press(Control::Up));
    assert_eq!(v.top(), 4);
}

#[test]
fn changed_content_keeps_the_top_valid() {
    let mut v = view(20, 5);
    v.step(15);
    assert_eq!(v.top(), 15);
    v.set_content(12, 5);
    assert_eq!(v.top(), 7);
    v.set_content(12, 10);
    assert_eq!(v.top(), 2, "a taller screen");
    v.set_content(12, 12);
    assert_eq!(v.top(), 0);
    v.set_content(30, 0);
    assert_eq!(v.fit(), 1, "the screen holds at least a row");
    v.set_content(30, 5);
    assert_eq!(v.top(), 0);
}

#[test]
fn setting_the_same_content_again_changes_nothing() {
    let mut v = view(20, 5);
    v.step(7);
    let before = v;
    v.set_content(20, 5);
    assert_eq!(v, before);
}

#[test]
fn to_top_returns_to_the_first_row() {
    let mut v = view(20, 5);
    v.step(7);
    v.to_top();
    assert_eq!(v.top(), 0);
}

#[test]
fn repeats_scroll_again_and_the_release_does_not() {
    let mut v = view(20, 5);
    let repeat = ControlEvent::key(
        Control::Down,
        EventFlags::from_bits(DOWN | EventFlags::REPEAT),
    );
    v.handle(0, &repeat);
    v.handle(0, &repeat);
    assert_eq!(v.top(), 2);
    assert_eq!(
        v.handle(
            0,
            &ControlEvent::key(Control::Down, EventFlags::from_bits(0))
        ),
        ScrollAction::Consumed
    );
    assert_eq!(v.top(), 2);
}

#[test]
fn no_closes_on_its_tap_and_its_press_is_taken() {
    let mut v = view(20, 5);
    assert_eq!(v.handle(0, &press(Control::No)), ScrollAction::Consumed);
    assert_eq!(v.handle(0, &tap(Control::No)), ScrollAction::Back);
}

/// The block clock reading (1500 a second) `ms` milliseconds after the first one of a test.
fn blocks(ms: u32) -> u32 {
    ms * 3 / 2
}

#[test]
fn the_knob_has_the_lists_feel_a_dead_zone_from_rest_then_a_row_per_detent_and_both_ends() {
    let mut v = view(20, 5);
    // the list's feel: the first counts from rest are swallowed
    assert_eq!(v.handle(0, &level(6)), ScrollAction::Consumed);
    assert_eq!(v.handle(0, &level(6)), ScrollAction::Consumed);
    assert_eq!(v.top(), 0);
    assert_eq!(v.handle(0, &level(6)), ScrollAction::Moved);
    assert_eq!(v.top(), 1);
    // turned back it moves up, and not below the first row
    v.handle(0, &level(-6));
    for _ in 0..6 {
        v.handle(0, &level(-6));
    }
    assert_eq!(v.top(), 0);
    // left alone it comes back to rest
    assert_eq!(v.handle(blocks(4000), &level(6)), ScrollAction::Consumed);
    assert_eq!(v.top(), 0);
    // turned a long way down it stops at the last position
    for _ in 0..200 {
        v.handle(0, &level(6));
    }
    assert_eq!(v.top(), 15);
}

#[test]
fn the_chords_are_the_events_it_acts_on() {
    assert_chords(ScrollView::CHORDS, ROLES, |e| {
        view(20, 5).handle(0, e) != ScrollAction::Unhandled
    });
}

#[test]
fn every_release_in_the_chords_has_its_press_taken_and_a_release_without_tap_is_no_tap() {
    assert_releases_have_their_press(ScrollView::CHORDS, ROLES, |e| {
        view(20, 5).handle(0, e) != ScrollAction::Unhandled
    });
    assert_a_release_without_tap_is_no_tap(ROLES, |e| {
        !matches!(
            view(20, 5).handle(0, e),
            ScrollAction::Unhandled | ScrollAction::Consumed
        )
    });
}
