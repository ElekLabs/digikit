use super::*;
use crate::{EventFlags, TurnCurve, TurnStep};

const DOWN: u8 = EventFlags::DOWN;

/// The class E feel as data: 6 counts per row.
fn cursor(count: usize, visible: usize, sens: i32) -> ListCursor {
    let part = TurnStep::new(256, 6, 1);
    ListCursor::new(
        count,
        visible,
        sens,
        TurnCurve::new(false, false, part, part),
    )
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

fn level(counts: i32, pushed: bool) -> ControlEvent {
    ControlEvent::turn(Control::Level, counts, false, pushed)
}

#[test]
fn the_list_stops_at_both_ends() {
    let mut c = cursor(3, 3, 16);
    assert_eq!(c.handle(&press(Control::Up)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
    assert_eq!(c.handle(&press(Control::Down)), ListAction::Moved);
    assert_eq!(c.handle(&press(Control::Down)), ListAction::Moved);
    assert_eq!(c.handle(&press(Control::Down)), ListAction::Consumed);
    assert_eq!(c.selected(), 2);
}

#[test]
fn a_repeat_record_moves_again() {
    let mut c = cursor(10, 4, 16);
    let repeat = ControlEvent::key(
        Control::Down,
        EventFlags::from_bits(DOWN | EventFlags::REPEAT),
    );
    c.handle(&repeat);
    c.handle(&repeat);
    assert_eq!(c.selected(), 2);
}

#[test]
fn func_pages_by_the_visible_rows_and_stops_at_the_end() {
    let mut c = cursor(10, 4, 16);
    c.handle(&func_press(Control::Down));
    assert_eq!(c.selected(), 4);
    c.handle(&func_press(Control::Down));
    c.handle(&func_press(Control::Down));
    assert_eq!(c.selected(), 9);
    c.handle(&func_press(Control::Up));
    assert_eq!(c.selected(), 5);
}

#[test]
fn left_and_right_adjust_by_one_or_half_the_sensitivity() {
    let mut c = cursor(3, 3, 16);
    assert_eq!(c.handle(&press(Control::Left)), ListAction::Adjusted(-1));
    assert_eq!(c.handle(&press(Control::Right)), ListAction::Adjusted(1));
    assert_eq!(
        c.handle(&func_press(Control::Left)),
        ListAction::Adjusted(-8)
    );
    assert_eq!(
        c.handle(&func_press(Control::Right)),
        ListAction::Adjusted(8)
    );
}

#[test]
fn yes_push_and_no_act_on_the_tap_only() {
    let mut c = cursor(4, 4, 16);
    c.select(2);
    assert_eq!(c.handle(&press(Control::Yes)), ListAction::Unhandled);
    assert_eq!(c.handle(&tap(Control::Yes)), ListAction::Picked(2));
    assert_eq!(c.handle(&tap(Control::LevelPush)), ListAction::Picked(2));
    assert_eq!(c.handle(&press(Control::No)), ListAction::Unhandled);
    assert_eq!(c.handle(&tap(Control::No)), ListAction::Back);
}

#[test]
fn an_empty_list_picks_nothing() {
    let mut c = cursor(0, 4, 16);
    assert_eq!(c.handle(&tap(Control::Yes)), ListAction::Unhandled);
}

#[test]
fn trig_and_page_keys_are_not_consumed_but_encoder_clicks_are() {
    let mut c = cursor(4, 4, 16);
    assert_eq!(c.handle(&press(Control::Trig(3))), ListAction::Unhandled);
    assert_eq!(c.handle(&press(Control::Page(1))), ListAction::Unhandled);
    assert_eq!(c.handle(&press(Control::Other)), ListAction::Unhandled);
    assert_eq!(
        c.handle(&press(Control::EncoderClick(2))),
        ListAction::Consumed
    );
}

#[test]
fn the_level_encoder_goes_through_the_curve_and_stops_at_the_ends() {
    let mut c = cursor(5, 5, 16);
    // divisor 6: 6 counts are one row, 12 are two
    assert_eq!(c.handle(&level(6, false)), ListAction::Moved);
    assert_eq!(c.selected(), 1);
    c.handle(&level(12, false));
    assert_eq!(c.selected(), 3);
    assert_eq!(c.handle(&level(-6, false)), ListAction::Moved);
    assert_eq!(c.selected(), 2);
    c.handle(&level(-600, false));
    assert_eq!(c.selected(), 0);
    assert_eq!(c.handle(&level(-6, false)), ListAction::Consumed);
    c.handle(&level(600, false));
    assert_eq!(c.selected(), 4);
}

#[test]
fn a_pushed_level_encoder_turns_eight_times_the_counts() {
    let mut c = cursor(20, 5, 16);
    // 6 counts x 8 = 48 counts = 8 rows
    c.handle(&level(6, true));
    assert_eq!(c.selected(), 8);
}

#[test]
fn an_empty_list_ignores_the_level_encoder() {
    let mut c = cursor(0, 4, 16);
    assert_eq!(c.handle(&level(6, false)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
}

#[test]
fn a_shrunk_list_clamps_the_selection_and_refills_the_window() {
    let mut c = cursor(20, 4, 16);
    c.select(19);
    assert_eq!(c.top(), 16);
    c.set_count(10);
    assert_eq!(c.selected(), 9);
    assert_eq!(c.top(), 6);
    c.set_count(2);
    assert_eq!(c.selected(), 1);
    assert_eq!(c.top(), 0);
}

#[test]
fn the_window_follows_the_cursor_edge() {
    let mut c = cursor(10, 3, 16);
    c.handle(&press(Control::Down));
    c.handle(&press(Control::Down));
    assert_eq!(c.top(), 0);
    c.handle(&press(Control::Down));
    assert_eq!(c.selected(), 3);
    assert_eq!(c.top(), 1);
    c.handle(&press(Control::Up));
    c.handle(&press(Control::Up));
    assert_eq!(c.top(), 1);
    c.handle(&press(Control::Up));
    assert_eq!(c.top(), 0);
}

#[test]
fn a_jump_keeps_the_selection_visible() {
    let mut c = cursor(20, 4, 16);
    c.select(15);
    assert_eq!(c.top(), 12);
    c.select(2);
    assert_eq!(c.top(), 2);
}
