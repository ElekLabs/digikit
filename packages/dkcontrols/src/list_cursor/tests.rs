use super::*;
use crate::chord_walk::{
    assert_a_release_without_tap_is_no_tap, assert_chords, assert_releases_have_their_press, ROLES,
};
use crate::{EventFlags, TurnCurve};

const DOWN: u8 = EventFlags::DOWN;

fn cursor(count: usize, visible: usize, sens: i32) -> ListCursor {
    ListCursor::new(count, visible, sens, TurnCurve::stock_list())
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

/// A list of two modules: header, 3 actions, header, 2 actions, header (empty module), header, 1 action. Rows 0, 4, 7 and 8 are headers.
const HEADERS: [usize; 4] = [0, 4, 7, 8];
fn is_action(row: usize) -> bool {
    !HEADERS.contains(&row)
}

fn grouped() -> ListCursor {
    let mut c = cursor(10, 4, 16);
    c.select_over(0, is_action);
    c
}

fn walk(c: &mut ListCursor, control: Control, steps: usize) -> alloc_free::Trail {
    let mut trail = alloc_free::Trail::default();
    for _ in 0..steps {
        c.handle_over(0, &press(control), is_action);
        trail.push(c.selected());
    }
    trail
}

/// A fixed buffer, as the crate has no allocator.
mod alloc_free {
    #[derive(Default)]
    pub struct Trail {
        rows: [usize; 16],
        len: usize,
    }
    impl Trail {
        pub fn push(&mut self, row: usize) {
            self.rows[self.len] = row;
            self.len += 1;
        }
        pub fn rows(&self) -> &[usize] {
            &self.rows[..self.len]
        }
    }
}

#[test]
fn a_selection_on_a_header_moves_to_the_next_row_that_can_be_selected() {
    let c = grouped();
    assert_eq!(c.selected(), 1);
    let mut c = cursor(10, 4, 16);
    c.select_over(4, is_action);
    assert_eq!(c.selected(), 5);
    // the end of the list: the last row that can be selected, not a header
    c.select_over(8, is_action);
    assert_eq!(c.selected(), 9);
    let mut tail = cursor(9, 4, 16);
    tail.select_over(8, is_action);
    assert_eq!(tail.selected(), 6);
}

#[test]
fn a_list_of_headers_only_keeps_the_row_it_was_given() {
    let mut c = cursor(3, 3, 16);
    c.select_over(1, |_| false);
    assert_eq!(c.selected(), 1);
    assert_eq!(
        c.handle_over(0, &press(Control::Down), |_| false),
        ListAction::Consumed
    );
    assert_eq!(c.selected(), 1);
}

#[test]
fn the_arrows_step_over_headers() {
    let mut c = grouped();
    assert_eq!(walk(&mut c, Control::Down, 7).rows(), [2, 3, 5, 6, 9, 9, 9]);
    assert_eq!(walk(&mut c, Control::Up, 7).rows(), [6, 5, 3, 2, 1, 1, 1]);
}

#[test]
fn an_arrow_at_the_first_or_last_row_that_can_be_selected_stays() {
    let mut c = grouped();
    assert_eq!(
        c.handle_over(0, &press(Control::Up), is_action),
        ListAction::Consumed
    );
    assert_eq!(c.selected(), 1);
    c.select_over(9, is_action);
    assert_eq!(
        c.handle_over(0, &press(Control::Down), is_action),
        ListAction::Consumed
    );
    assert_eq!(c.selected(), 9);
}

#[test]
fn func_pages_land_on_a_row_that_can_be_selected() {
    let mut c = grouped();
    // from 1 a page of 4 rows is row 5, an action
    c.handle_over(0, &func_press(Control::Down), is_action);
    assert_eq!(c.selected(), 5);
    // from 5 the page is row 9 (the end), an action
    c.handle_over(0, &func_press(Control::Down), is_action);
    assert_eq!(c.selected(), 9);
    // up from 9 the page is row 5; up again row 1
    c.handle_over(0, &func_press(Control::Up), is_action);
    c.handle_over(0, &func_press(Control::Up), is_action);
    assert_eq!(c.selected(), 1);
    // a page that ends on a header goes on past it: from 3 a page down is row 7, a header, then 8, then 9
    c.select_over(3, is_action);
    c.handle_over(0, &func_press(Control::Down), is_action);
    assert_eq!(c.selected(), 9);
    // a page up from 6 is row 2, an action
    c.select_over(6, is_action);
    c.handle_over(0, &func_press(Control::Up), is_action);
    assert_eq!(c.selected(), 2);
}

#[test]
fn a_page_whose_end_has_only_headers_beyond_it_stops_on_the_last_row_that_can_be_selected() {
    let mut c = cursor(10, 4, 16);
    c.select_over(3, is_action);
    // rows 7 and 8 are headers and the list ends at 9: the target 7 goes on to 9
    c.handle_over(0, &func_press(Control::Down), is_action);
    assert_eq!(c.selected(), 9);
    // with the last rows all headers the page stops on the last action
    let tail_headers = |r: usize| r < 6;
    let mut d = cursor(10, 4, 16);
    d.select_over(3, tail_headers);
    d.handle_over(0, &func_press(Control::Down), tail_headers);
    assert_eq!(d.selected(), 5);
}

#[test]
fn the_level_encoder_skips_headers_both_ways() {
    let mut c = grouped();
    // a large swallowed event drains the bucket, then 6 counts are one row (finding 201)
    let turn = |c: &mut ListCursor, counts: i32| {
        c.handle_over(0, &level(counts * 100, false), is_action);
        c.handle_over(0, &level(counts, false), is_action);
        c.selected()
    };
    assert_eq!(
        [
            turn(&mut c, 6),
            turn(&mut c, 6),
            turn(&mut c, 6),
            turn(&mut c, 6),
            turn(&mut c, 6)
        ],
        [2, 3, 5, 6, 9]
    );
    assert_eq!(
        [
            turn(&mut c, -6),
            turn(&mut c, -6),
            turn(&mut c, -6),
            turn(&mut c, -6),
            turn(&mut c, -6)
        ],
        [6, 5, 3, 2, 1]
    );
}

#[test]
fn a_pick_never_fires_on_a_row_that_cannot_be_selected() {
    // the selection is on a header (select, which takes every row): the call moves it to a row that can be picked first
    let mut c = cursor(10, 4, 16);
    c.select(4);
    assert_eq!(
        c.handle_over(0, &tap(Control::Yes), is_action),
        ListAction::Picked(5)
    );
    // no row can be: nothing is picked
    let mut c = cursor(3, 3, 16);
    assert_eq!(
        c.handle_over(0, &tap(Control::Yes), |_| false),
        ListAction::Consumed
    );
    assert_eq!(
        c.handle_over(0, &tap(Control::LevelPush), |_| false),
        ListAction::Consumed
    );
}

#[test]
fn an_empty_list_keeps_row_zero_and_picks_nothing() {
    let mut c = cursor(0, 4, 16);
    assert_eq!(
        c.handle_over(0, &press(Control::Down), is_action),
        ListAction::Consumed
    );
    assert_eq!(
        c.handle_over(0, &tap(Control::Yes), is_action),
        ListAction::Unhandled
    );
    assert_eq!(c.selected(), 0);
}

#[test]
fn rows_that_shrink_under_the_cursor_leave_it_on_a_row_that_can_be_selected() {
    let mut c = cursor(10, 4, 16);
    c.select_over(9, is_action);
    // the rows shrink to 6 without set_count: 9 is past the end; the last row (5) is an action
    c.count = 6;
    assert_eq!(
        c.handle_over(0, &tap(Control::Yes), is_action),
        ListAction::Picked(5)
    );
    assert!(c.top() + 4 > c.selected() && c.top() <= c.selected());
    // shrunk so that the last row is a header: the nearest before it
    let mut c = cursor(10, 4, 16);
    c.select_over(9, is_action);
    c.count = 5;
    assert_eq!(
        c.handle_over(0, &tap(Control::Yes), is_action),
        ListAction::Picked(3)
    );
}

#[test]
fn a_list_of_headers_only_picks_nothing_and_does_not_move() {
    let mut c = cursor(3, 3, 16);
    c.select_over(1, |_| false);
    assert_eq!(
        c.handle_over(0, &press(Control::Down), |_| false),
        ListAction::Consumed
    );
    assert_eq!(c.selected(), 1);
    assert_eq!(
        c.handle_over(0, &level(40, false), |_| false),
        ListAction::Consumed
    );
    assert_eq!(c.selected(), 1);
}

#[test]
fn a_stale_header_selection_at_the_end_settles_before_the_move() {
    // the last rows became headers under a cursor that stood on one of them: the cursor settles on the last action, and Down stays
    let mut c = cursor(10, 4, 16);
    c.select(9);
    let tail = |row: usize| row <= 5;
    assert_eq!(
        c.handle_over(0, &press(Control::Down), tail),
        ListAction::Consumed
    );
    assert_eq!(c.selected(), 5);
    // Up from a stale header at the end lands on the action above the settled one
    let mut c = cursor(10, 4, 16);
    c.select(9);
    assert_eq!(
        c.handle_over(0, &press(Control::Up), tail),
        ListAction::Moved
    );
    assert_eq!(c.selected(), 4);
}

#[test]
fn a_selection_that_follows_the_window_keeps_it_over_the_row() {
    let mut c = grouped();
    walk(&mut c, Control::Down, 5);
    assert_eq!(c.selected(), 9);
    assert!(c.top() <= 9 && 9 < c.top() + 4);
}

/// No cap on the rows: a list past 5000 rows scrolls and selects to its last row.
#[test]
fn a_list_of_many_rows_selects_to_its_last_row() {
    let mut c = cursor(6000, 5, 16);
    c.select(5999);
    assert_eq!(c.selected(), 5999);
    assert_eq!(c.count(), 6000);
    assert_eq!(c.handle(0, &func_press(Control::Up)), ListAction::Moved);
    assert_eq!(c.selected(), 5994);
    for _ in 0..5 {
        c.handle(0, &press(Control::Down));
    }
    assert_eq!(c.selected(), 5999);
    let mut wide = cursor(usize::MAX, 5, 16);
    wide.select(usize::MAX);
    assert_eq!(wide.count(), usize::MAX);
}
