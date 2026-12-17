use super::*;
use crate::chord_walk::{assert_a_release_without_tap_is_no_tap, assert_chords, ROLES};
use crate::EventFlags;

const DOWN: u8 = EventFlags::DOWN;

fn press(control: Control, bits: u8) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(bits))
}

#[test]
fn a_trig_key_switches_the_cell_of_its_page() {
    let mut t = TrackToggle::new(2);
    assert_eq!(
        t.handle(&press(Control::Trig(0), DOWN)),
        ToggleAction::Toggle(0)
    );
    assert_eq!(
        t.handle(&press(Control::Trig(15), DOWN)),
        ToggleAction::Toggle(15)
    );
    t.handle(&press(Control::Down, DOWN));
    assert_eq!(
        t.handle(&press(Control::Trig(2), DOWN)),
        ToggleAction::Toggle(18)
    );
}

#[test]
fn a_repeat_and_a_release_switch_nothing_and_func_does_not_matter() {
    let mut t = TrackToggle::new(1);
    assert_eq!(
        t.handle(&press(Control::Trig(3), DOWN | EventFlags::REPEAT)),
        ToggleAction::Consumed
    );
    assert_eq!(
        t.handle(&press(Control::Trig(3), EventFlags::TAP)),
        ToggleAction::Consumed
    );
    assert_eq!(
        t.handle(&press(Control::Trig(3), DOWN | EventFlags::FUNC)),
        ToggleAction::Toggle(3)
    );
}

#[test]
fn up_and_down_change_the_page_and_clamp_at_the_ends() {
    let mut t = TrackToggle::new(2);
    assert_eq!(t.handle(&press(Control::Up, DOWN)), ToggleAction::Consumed);
    assert_eq!(t.page(), 0);
    assert_eq!(
        t.handle(&press(Control::Down, DOWN)),
        ToggleAction::PageChanged
    );
    assert_eq!(t.page(), 1);
    assert_eq!(
        t.handle(&press(Control::Down, DOWN | EventFlags::REPEAT)),
        ToggleAction::Consumed
    );
    assert_eq!(t.page(), 1);
    assert_eq!(
        t.handle(&press(Control::Up, DOWN)),
        ToggleAction::PageChanged
    );
    assert_eq!(t.page(), 0);
}

#[test]
fn a_screen_of_no_pages_has_one() {
    let mut t = TrackToggle::new(0);
    assert_eq!(t.pages(), 1);
    assert_eq!(
        t.handle(&press(Control::Down, DOWN)),
        ToggleAction::Consumed
    );
}

#[test]
fn the_chords_are_the_events_it_acts_on() {
    assert_chords(TrackToggle::CHORDS, ROLES, |e| {
        TrackToggle::new(2).handle(e) != ToggleAction::Unhandled
    });
}

#[test]
fn a_release_without_tap_is_no_tap() {
    assert_a_release_without_tap_is_no_tap(ROLES, |e| {
        !matches!(
            TrackToggle::new(2).handle(e),
            ToggleAction::Unhandled | ToggleAction::Consumed
        )
    });
}
