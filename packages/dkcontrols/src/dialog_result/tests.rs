use super::*;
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
