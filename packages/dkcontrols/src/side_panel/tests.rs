use crate::{Control, ControlEvent, EventFlags, PanelAction, PanelSide, SidePanel};

fn key(control: Control, flags: u8) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(flags))
}

fn press(control: Control) -> ControlEvent {
    key(control, EventFlags::DOWN)
}

fn release(control: Control) -> ControlEvent {
    key(control, EventFlags::TAP)
}

fn panel(side: PanelSide) -> SidePanel {
    let mut panel = SidePanel::new(side);
    panel.show(5, 0);
    panel
}

#[test]
fn the_arrow_back_to_the_list_leaves_and_the_other_does_nothing() {
    let mut left = panel(PanelSide::Left);
    assert_eq!(left.handle(0, &press(Control::Right)), PanelAction::Leave);
    assert_eq!(left.handle(0, &press(Control::Left)), PanelAction::Consumed);
    let mut right = panel(PanelSide::Right);
    assert_eq!(right.handle(0, &press(Control::Left)), PanelAction::Leave);
    assert_eq!(
        right.handle(0, &press(Control::Right)),
        PanelAction::Consumed
    );
}

#[test]
fn no_leaves_on_a_tap_only() {
    let mut p = panel(PanelSide::Left);
    assert_eq!(p.handle(0, &press(Control::No)), PanelAction::Consumed);
    assert_eq!(p.handle(0, &release(Control::No)), PanelAction::Leave);
}

#[test]
fn the_repeat_and_release_of_the_leaving_arrow_are_consumed() {
    let mut p = panel(PanelSide::Left);
    assert_eq!(p.handle(0, &press(Control::Right)), PanelAction::Leave);
    assert_eq!(p.handle(0, &release(Control::Right)), PanelAction::Consumed);
}

#[test]
fn up_down_and_yes_are_the_rows_cursor() {
    let mut p = panel(PanelSide::Right);
    assert_eq!(p.handle(0, &press(Control::Down)), PanelAction::Moved);
    assert_eq!(p.selected(), 1);
    assert_eq!(p.handle(0, &press(Control::Yes)), PanelAction::Consumed);
    assert_eq!(p.handle(0, &release(Control::Yes)), PanelAction::Picked(1));
    assert_eq!(p.handle(0, &press(Control::Up)), PanelAction::Moved);
    assert_eq!(p.handle(0, &press(Control::Up)), PanelAction::Consumed);
}

#[test]
fn a_key_that_is_not_the_panels_is_unhandled() {
    let mut p = panel(PanelSide::Left);
    assert_eq!(
        p.handle(0, &press(Control::Trig(2))),
        PanelAction::Unhandled
    );
}

#[test]
fn show_clamps_the_row_and_the_visible_rows_set_the_page() {
    let mut p = SidePanel::new(PanelSide::Left);
    p.show(3, 9);
    assert_eq!((p.count(), p.selected()), (3, 2));
    p.show(20, 0);
    p.set_visible(4);
    assert_eq!(
        p.handle(0, &key(Control::Down, EventFlags::DOWN | EventFlags::FUNC)),
        PanelAction::Moved
    );
    assert_eq!(p.selected(), 4);
}
