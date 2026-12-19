use super::*;
use crate::chord_walk::{
    assert_a_release_without_tap_is_no_tap, assert_chords, assert_releases_have_their_press, ROLES,
};
use crate::{EventFlags, TurnCurve, TurnStep};

const DOWN: u8 = EventFlags::DOWN;

/// The stock list encoder's config, class E of finding 201: lockout on, rows not x256, 6 counts per row, coarse steps of 4; the list's push factor of 8 is the coarse multiplier (finding 202 section 2).
fn cursor(count: usize, visible: usize, sens: i32) -> ListCursor {
    let normal = TurnStep::new(0, 6, 1, false);
    let coarse = TurnStep::new(0, 6, 4, false);
    ListCursor::new(
        count,
        visible,
        sens,
        TurnCurve::new(false, normal, coarse, 1, 8),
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
    assert_eq!(c.handle(0, &press(Control::Up)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
    assert_eq!(c.handle(0, &press(Control::Down)), ListAction::Moved);
    assert_eq!(c.handle(0, &press(Control::Down)), ListAction::Moved);
    assert_eq!(c.handle(0, &press(Control::Down)), ListAction::Consumed);
    assert_eq!(c.selected(), 2);
}

#[test]
fn a_repeat_record_moves_again() {
    let mut c = cursor(10, 4, 16);
    let repeat = ControlEvent::key(
        Control::Down,
        EventFlags::from_bits(DOWN | EventFlags::REPEAT),
    );
    c.handle(0, &repeat);
    c.handle(0, &repeat);
    assert_eq!(c.selected(), 2);
}

#[test]
fn func_pages_by_the_visible_rows_and_stops_at_the_end() {
    let mut c = cursor(10, 4, 16);
    c.handle(0, &func_press(Control::Down));
    assert_eq!(c.selected(), 4);
    c.handle(0, &func_press(Control::Down));
    c.handle(0, &func_press(Control::Down));
    assert_eq!(c.selected(), 9);
    c.handle(0, &func_press(Control::Up));
    assert_eq!(c.selected(), 5);
}

#[test]
fn left_and_right_adjust_by_one_or_half_the_sensitivity() {
    let mut c = cursor(3, 3, 16);
    assert_eq!(c.handle(0, &press(Control::Left)), ListAction::Adjusted(-1));
    assert_eq!(c.handle(0, &press(Control::Right)), ListAction::Adjusted(1));
    assert_eq!(
        c.handle(0, &func_press(Control::Left)),
        ListAction::Adjusted(-8)
    );
    assert_eq!(
        c.handle(0, &func_press(Control::Right)),
        ListAction::Adjusted(8)
    );
}

#[test]
fn yes_push_and_no_act_on_the_tap_only() {
    let mut c = cursor(4, 4, 16);
    c.select(2);
    // the press is taken (its tap acts), and does nothing
    assert_eq!(c.handle(0, &press(Control::Yes)), ListAction::Consumed);
    assert_eq!(c.handle(0, &tap(Control::Yes)), ListAction::Picked(2));
    assert_eq!(c.handle(0, &tap(Control::LevelPush)), ListAction::Picked(2));
    assert_eq!(c.handle(0, &press(Control::No)), ListAction::Consumed);
    assert_eq!(c.handle(0, &tap(Control::No)), ListAction::Back);
}

#[test]
fn an_empty_list_picks_nothing() {
    let mut c = cursor(0, 4, 16);
    assert_eq!(c.handle(0, &tap(Control::Yes)), ListAction::Unhandled);
}

#[test]
fn trig_and_page_keys_are_not_consumed_but_encoder_clicks_are() {
    let mut c = cursor(4, 4, 16);
    assert_eq!(c.handle(0, &press(Control::Trig(3))), ListAction::Unhandled);
    assert_eq!(c.handle(0, &press(Control::Page(1))), ListAction::Unhandled);
    assert_eq!(c.handle(0, &press(Control::Other)), ListAction::Unhandled);
    assert_eq!(
        c.handle(0, &press(Control::EncoderClick(2))),
        ListAction::Consumed
    );
}

#[test]
fn a_knob_at_rest_swallows_its_first_counts() {
    // the bucket starts at 48: an event emits only at 24 or less, and each swallowed event takes 3 per count (finding 201)
    let mut c = cursor(5, 5, 16);
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Consumed);
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Moved);
    assert_eq!(c.selected(), 1);
}

#[test]
fn a_step_locks_the_encoder_until_swallowed_counts_drain_the_bucket() {
    let mut c = cursor(10, 5, 16);
    for _ in 0..2 {
        c.handle(0, &level(6, false));
    }
    c.handle(0, &level(6, false));
    assert_eq!(c.selected(), 1);
    // the step charged 48: the bucket is 60, two events are swallowed (60 to 42 to 24), the third passes
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Consumed);
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Consumed);
    assert_eq!(c.selected(), 1);
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Moved);
    assert_eq!(c.selected(), 2);
}

#[test]
fn counts_below_a_row_wait_in_the_residue_and_one_event_can_step_several_rows() {
    let mut c = cursor(20, 5, 16);
    // 600 counts from rest are swallowed whole and drain the bucket to 0
    assert_eq!(c.handle(0, &level(600, false)), ListAction::Consumed);
    // 3 + 3 counts are one row: the residue carries
    assert_eq!(c.handle(0, &level(3, false)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
    assert_eq!(c.handle(0, &level(3, false)), ListAction::Moved);
    assert_eq!(c.selected(), 1);
    // the bucket is 48 again: drain it with a large swallowed event, then 12 counts are two rows
    c.handle(0, &level(600, false));
    c.handle(0, &level(12, false));
    assert_eq!(c.selected(), 3);
}

#[test]
fn the_level_encoder_stops_at_the_ends() {
    let mut c = cursor(5, 5, 16);
    c.handle(0, &level(600, false));
    assert_eq!(c.handle(0, &level(600, false)), ListAction::Moved);
    assert_eq!(c.selected(), 4);
    c.handle(0, &level(-600, false));
    c.handle(0, &level(-600, false));
    assert_eq!(c.selected(), 0);
    c.handle(0, &level(-600, false));
    assert_eq!(c.handle(0, &level(-600, false)), ListAction::Consumed);
    assert_eq!(c.selected(), 0);
}

#[test]
fn a_pushed_level_encoder_is_the_coarse_event() {
    let mut c = cursor(100, 5, 16);
    // finding 201 section 1 and 2: the pushed event takes the coarse multiplier (6 x 8 = 48 counts), the coarse step (0, 6, 4) and a velocity reset.
    // The first event is swallowed (the bucket of 48 is above 24: it drains by 3 x 48); the second is 48 counts: quotient 8, step 4 = 32 rows
    c.handle(0, &level(6, true));
    assert_eq!(c.selected(), 0);
    c.handle(0, &level(6, true));
    assert_eq!(c.selected(), 32);
}

#[test]
fn an_empty_list_ignores_the_level_encoder() {
    let mut c = cursor(0, 4, 16);
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Consumed);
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
    c.handle(0, &press(Control::Down));
    c.handle(0, &press(Control::Down));
    assert_eq!(c.top(), 0);
    c.handle(0, &press(Control::Down));
    assert_eq!(c.selected(), 3);
    assert_eq!(c.top(), 1);
    c.handle(0, &press(Control::Up));
    c.handle(0, &press(Control::Up));
    assert_eq!(c.top(), 1);
    c.handle(0, &press(Control::Up));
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

/// A list with rows and the selection in the middle, so every chord applies.
#[test]
fn the_chords_are_the_events_it_acts_on() {
    assert_chords(ListCursor::CHORDS, ROLES, |e| {
        cursor(5, 3, 16).handle(0, e) != ListAction::Unhandled
    });
}

#[test]
fn every_release_in_the_chords_has_its_press_taken_and_a_release_without_tap_is_no_tap() {
    assert_releases_have_their_press(ListCursor::CHORDS, ROLES, |e| {
        cursor(5, 3, 16).handle(0, e) != ListAction::Unhandled
    });
    assert_a_release_without_tap_is_no_tap(ROLES, |e| {
        !matches!(
            cursor(5, 3, 16).handle(0, e),
            ListAction::Unhandled | ListAction::Consumed
        )
    });
}

/// The block clock reading (1500 a second) `ms` milliseconds after the first one of a test.
fn blocks(ms: u32) -> u32 {
    ms * 3 / 2
}

/// The trap of a behaviour that waits to be ticked: a list nobody settled kept the bucket it had, so a knob left alone never came back to rest. Time is an argument now.
#[test]
fn a_knob_left_alone_comes_back_to_rest_and_swallows_its_first_counts_again() {
    let mut c = cursor(10, 5, 16);
    // two swallowed events drain the bucket from 48 to 12, where the next event would step
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Consumed);
    assert_eq!(c.handle(0, &level(6, false)), ListAction::Consumed);
    // four seconds later the bucket has refilled to 48: the knob is at rest and swallows again
    assert_eq!(
        c.handle(blocks(4000), &level(6, false)),
        ListAction::Consumed
    );
    assert_eq!(c.selected(), 0);
}

#[test]
fn a_knob_left_alone_for_a_second_is_not_at_rest_yet() {
    let mut c = cursor(10, 5, 16);
    c.handle(0, &level(6, false));
    c.handle(0, &level(6, false));
    // 1 s refills the bucket by 10: 22, below the 24 where an event steps
    assert_eq!(c.handle(blocks(1000), &level(6, false)), ListAction::Moved);
    assert_eq!(c.selected(), 1);
}
