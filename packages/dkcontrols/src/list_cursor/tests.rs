use super::*;
use crate::EventFlags;

const DOWN: u8 = EventFlags::DOWN;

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
    let mut c = ListCursor::new(3, 3, 16);
    assert_eq!(c.handle(&press(Control::Up)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
    assert_eq!(c.handle(&press(Control::Down)), ListAction::Moved);
    assert_eq!(c.handle(&press(Control::Down)), ListAction::Moved);
    assert_eq!(c.handle(&press(Control::Down)), ListAction::Consumed);
    assert_eq!(c.selected(), 2);
}

#[test]
fn a_repeat_record_moves_again() {
    let mut c = ListCursor::new(10, 4, 16);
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
    let mut c = ListCursor::new(10, 4, 16);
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
    let mut c = ListCursor::new(3, 3, 16);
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
    let mut c = ListCursor::new(4, 4, 16);
    c.select(2);
    assert_eq!(c.handle(&press(Control::Yes)), ListAction::Unhandled);
    assert_eq!(c.handle(&tap(Control::Yes)), ListAction::Picked(2));
    assert_eq!(c.handle(&tap(Control::LevelPush)), ListAction::Picked(2));
    assert_eq!(c.handle(&press(Control::No)), ListAction::Unhandled);
    assert_eq!(c.handle(&tap(Control::No)), ListAction::Back);
}

#[test]
fn an_empty_list_picks_nothing() {
    let mut c = ListCursor::new(0, 4, 16);
    assert_eq!(c.handle(&tap(Control::Yes)), ListAction::Unhandled);
}

#[test]
fn trig_and_page_keys_are_not_consumed_but_encoder_clicks_are() {
    let mut c = ListCursor::new(4, 4, 16);
    assert_eq!(c.handle(&press(Control::Trig(3))), ListAction::Unhandled);
    assert_eq!(c.handle(&press(Control::Page(1))), ListAction::Unhandled);
    assert_eq!(c.handle(&press(Control::Other)), ListAction::Unhandled);
    assert_eq!(
        c.handle(&press(Control::EncoderClick(2))),
        ListAction::Consumed
    );
}

#[test]
fn the_level_encoder_needs_six_counts_for_a_row() {
    let mut c = ListCursor::new(5, 5, 16);
    assert_eq!(c.handle(&level(5, false)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
    assert_eq!(c.handle(&level(1, false)), ListAction::Moved);
    assert_eq!(c.selected(), 1);
    // 6 counts the other way is back one row, and the ends stop
    assert_eq!(c.handle(&level(-6, false)), ListAction::Moved);
    assert_eq!(c.handle(&level(-60, false)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
    c.handle(&level(600, false));
    assert_eq!(c.selected(), 4);
}

#[test]
fn a_pushed_level_encoder_moves_eight_times_the_counts() {
    let mut c = ListCursor::new(20, 5, 16);
    // 3 counts x 8 = 24 counts = 4 rows
    c.handle(&level(3, true));
    assert_eq!(c.selected(), 4);
}

#[test]
fn the_window_follows_the_cursor_edge() {
    let mut c = ListCursor::new(10, 3, 16);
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
    let mut c = ListCursor::new(20, 4, 16);
    c.select(15);
    assert_eq!(c.top(), 12);
    c.select(2);
    assert_eq!(c.top(), 2);
}
