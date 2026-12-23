use super::*;
use crate::chord_walk::{
    assert_a_release_without_tap_is_no_tap, assert_chords, assert_releases_have_their_press, ROLES,
};
use crate::EventFlags;

fn press(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::DOWN))
}

fn tap(control: Control) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(EventFlags::TAP))
}

#[test]
fn left_and_right_open_the_panels_a_view_has() {
    let mut p = SidePanel::new(true, true);
    assert_eq!(
        p.handle(&press(Control::Left)),
        PanelAction::Open(PanelSide::Left)
    );
    assert_eq!(p.open(), Some(PanelSide::Left));
    let mut p = SidePanel::new(true, true);
    assert_eq!(
        p.handle(&press(Control::Right)),
        PanelAction::Open(PanelSide::Right)
    );
}

#[test]
fn a_panel_the_view_lacks_never_opens() {
    // a sound browser: left only; RIGHT never opens the inherited right builder
    let mut p = SidePanel::new(true, false);
    assert_eq!(p.handle(&press(Control::Right)), PanelAction::Ignored);
    assert_eq!(p.open(), None);
    let mut p = SidePanel::new(false, true);
    assert_eq!(p.handle(&press(Control::Left)), PanelAction::Ignored);
}

#[test]
fn the_opposite_arrow_returns_and_the_same_arrow_does_nothing() {
    let mut p = SidePanel::new(true, true);
    p.handle(&press(Control::Left));
    assert_eq!(p.handle(&press(Control::Left)), PanelAction::Ignored);
    assert_eq!(p.open(), Some(PanelSide::Left));
    assert_eq!(p.handle(&press(Control::Right)), PanelAction::BackToMain);
    assert_eq!(p.open(), None);
    p.handle(&press(Control::Right));
    assert_eq!(p.handle(&press(Control::Left)), PanelAction::BackToMain);
}

#[test]
fn no_steps_back_panel_then_main_then_close() {
    let mut p = SidePanel::new(true, true);
    p.handle(&press(Control::Right));
    assert_eq!(p.handle(&press(Control::No)), PanelAction::Ignored);
    assert_eq!(p.handle(&tap(Control::No)), PanelAction::BackToMain);
    assert_eq!(p.handle(&tap(Control::No)), PanelAction::Close);
}

#[test]
fn close_returns_to_the_main_list_from_either_panel_and_is_safe_to_repeat() {
    let mut p = SidePanel::new(true, true);
    p.handle(&press(Control::Left));
    p.close();
    assert_eq!(p.open(), None);
    p.handle(&press(Control::Right));
    assert_eq!(p.open(), Some(PanelSide::Right));
    p.close();
    p.close();
    assert_eq!(p.open(), None);
    // the flags stay: the panel opens again
    assert_eq!(
        p.handle(&press(Control::Left)),
        PanelAction::Open(PanelSide::Left)
    );
}

#[test]
fn the_right_panel_does_not_open_when_the_owner_has_nothing_to_show() {
    let mut p = SidePanel::new(true, true);
    assert_eq!(
        p.handle_with(&press(Control::Right), false),
        PanelAction::Ignored
    );
    assert_eq!(p.open(), None);
    assert_eq!(
        p.handle_with(&press(Control::Left), false),
        PanelAction::Open(PanelSide::Left)
    );
    p.close();
    assert_eq!(
        p.handle_with(&press(Control::Right), true),
        PanelAction::Open(PanelSide::Right)
    );
}

#[test]
fn other_keys_go_to_the_active_list() {
    let mut p = SidePanel::new(true, true);
    assert_eq!(p.handle(&press(Control::Up)), PanelAction::Unhandled);
    assert_eq!(p.handle(&tap(Control::Yes)), PanelAction::Unhandled);
}

/// A view with both panels, main list active, so every chord applies.
#[test]
fn the_chords_are_the_events_it_acts_on() {
    assert_chords(SidePanel::CHORDS, ROLES, |e| {
        SidePanel::new(true, true).handle(e) != PanelAction::Unhandled
    });
}

#[test]
fn every_release_in_the_chords_has_its_press_taken_and_a_release_without_tap_is_no_tap() {
    assert_releases_have_their_press(SidePanel::CHORDS, ROLES, |e| {
        SidePanel::new(true, true).handle(e) != PanelAction::Unhandled
    });
    assert_a_release_without_tap_is_no_tap(ROLES, |e| {
        !matches!(
            SidePanel::new(true, true).handle(e),
            PanelAction::Unhandled | PanelAction::Ignored
        )
    });
}
