use super::*;
use crate::chord_walk::{
    assert_a_release_without_tap_is_no_tap, assert_chords, assert_releases_have_their_press, ROLES,
};
use crate::EventFlags;

fn press(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::DOWN))
}

fn repeat(control: Control) -> ControlEvent {
    ControlEvent::key(
        control,
        EventFlags::from_bits(EventFlags::DOWN | EventFlags::REPEAT),
    )
}

fn tap(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::TAP))
}

#[test]
fn confirm_closes_then_calls_back() {
    let mut d = DialogResult::confirm(false);
    assert_eq!(
        d.handle(&tap(Control::Yes)),
        DialogAction::Steps(DialogStep::Close, Some(DialogStep::Confirmed(true)))
    );
    assert_eq!(
        d.handle(&tap(Control::No)),
        DialogAction::Steps(DialogStep::Close, Some(DialogStep::Confirmed(false)))
    );
}

#[test]
fn confirm_swallows_all_else_and_passes_trig_only_when_flagged() {
    let mut d = DialogResult::confirm(false);
    assert_eq!(d.handle(&press(Control::Yes)), DialogAction::Swallowed);
    assert_eq!(d.handle(&press(Control::Trig(0))), DialogAction::Swallowed);
    let mut d = DialogResult::confirm(true);
    assert_eq!(d.handle(&press(Control::Trig(0))), DialogAction::Unhandled);
    assert_eq!(d.handle(&press(Control::Up)), DialogAction::Swallowed);
}

#[test]
fn choice_calls_back_then_closes() {
    let mut d = DialogResult::choice(3, true);
    d.handle(&press(Control::Down));
    assert_eq!(
        d.handle(&tap(Control::Yes)),
        DialogAction::Steps(DialogStep::Chosen(1), Some(DialogStep::Close))
    );
    assert_eq!(
        d.handle(&tap(Control::LevelPush)),
        DialogAction::Steps(DialogStep::Chosen(1), Some(DialogStep::Close))
    );
}

#[test]
fn choice_no_closes_without_a_callback() {
    let mut d = DialogResult::choice(3, true);
    assert_eq!(
        d.handle(&tap(Control::No)),
        DialogAction::Steps(DialogStep::Close, None)
    );
}

#[test]
fn choice_moves_on_the_first_press_only_and_clamps() {
    let mut d = DialogResult::choice(3, true);
    assert_eq!(d.handle(&press(Control::Down)), DialogAction::Moved(1));
    assert_eq!(d.handle(&repeat(Control::Down)), DialogAction::Swallowed);
    assert_eq!(d.index(), 1);
    assert_eq!(d.handle(&press(Control::Down)), DialogAction::Moved(2));
    assert_eq!(d.handle(&press(Control::Down)), DialogAction::Swallowed);
    assert_eq!(d.index(), 2);
    assert_eq!(d.handle(&press(Control::Up)), DialogAction::Moved(1));
}

#[test]
fn choice_axis_follows_the_flag() {
    let mut v = DialogResult::choice(3, true);
    assert_eq!(v.handle(&press(Control::Right)), DialogAction::Swallowed);
    let mut h = DialogResult::choice(3, false);
    assert_eq!(h.handle(&press(Control::Down)), DialogAction::Swallowed);
    assert_eq!(h.handle(&press(Control::Right)), DialogAction::Moved(1));
}

#[test]
fn choice_leaves_func_to_the_view() {
    let mut d = DialogResult::choice(3, true);
    let func = ControlEvent::key(
        Control::Down,
        EventFlags::from_bits(EventFlags::DOWN | EventFlags::FUNC),
    );
    assert_eq!(d.handle(&func), DialogAction::Unhandled);
}

#[test]
fn an_empty_choice_picks_nothing() {
    let mut d = DialogResult::choice(0, true);
    assert_eq!(d.handle(&tap(Control::Yes)), DialogAction::Swallowed);
}

fn acted(action: DialogAction) -> bool {
    !matches!(action, DialogAction::Swallowed | DialogAction::Unhandled)
}

#[test]
fn the_confirm_chords_are_the_events_it_acts_on() {
    assert_chords(DialogResult::CONFIRM_CHORDS, ROLES, |e| {
        acted(DialogResult::confirm(false).handle(e))
    });
}

/// A choice of three with the middle entry highlighted, so both directions move.
#[test]
fn the_choice_chords_are_the_events_it_acts_on() {
    for (vertical, chords, forward) in [
        (true, DialogResult::VERTICAL_CHOICE_CHORDS, Control::Down),
        (
            false,
            DialogResult::HORIZONTAL_CHOICE_CHORDS,
            Control::Right,
        ),
    ] {
        assert_chords(chords, ROLES, |e| {
            let mut d = DialogResult::choice(3, vertical);
            d.handle(&ControlEvent::key(
                forward,
                EventFlags::from_bits(EventFlags::DOWN),
            ));
            acted(d.handle(e))
        });
    }
}

/// The window swallows what it does not list, so a taken press is any answer but `Unhandled`.
#[test]
fn every_release_in_the_chords_has_its_press_taken_and_a_release_without_tap_is_no_tap() {
    assert_releases_have_their_press(DialogResult::CONFIRM_CHORDS, ROLES, |e| {
        DialogResult::confirm(false).handle(e) != DialogAction::Unhandled
    });
    assert_a_release_without_tap_is_no_tap(ROLES, |e| {
        acted(DialogResult::confirm(false).handle(e))
    });
    for (vertical, chords) in [
        (true, DialogResult::VERTICAL_CHOICE_CHORDS),
        (false, DialogResult::HORIZONTAL_CHOICE_CHORDS),
    ] {
        assert_releases_have_their_press(chords, ROLES, |e| {
            DialogResult::choice(3, vertical).handle(e) != DialogAction::Unhandled
        });
        assert_a_release_without_tap_is_no_tap(ROLES, |e| {
            acted(DialogResult::choice(3, vertical).handle(e))
        });
    }
}
