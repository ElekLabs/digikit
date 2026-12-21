extern crate std;
use super::*;
use crate::chord_walk::{
    assert_a_release_without_tap_is_no_tap, assert_chords, assert_releases_have_their_press, ROLES,
};
use crate::{Cell, CellKind, TurnCurve};
use std::{vec, vec::Vec};

struct Fake(Vec<Cell>);

impl Cells for Fake {
    fn count(&self) -> usize {
        self.0.len()
    }
    fn cell(&self, index: usize) -> Cell {
        self.0[index]
    }
}

/// The block clock reading (1500 a second) `ms` milliseconds after the first one of a test.
fn blocks(ms: u32) -> u32 {
    ms * 3 / 2
}

fn number(min: i32, max: i32, value: i32) -> Cell {
    Cell {
        kind: CellKind::Number { min, max },
        value,
        curve: TurnCurve::detent(),
    }
}

fn choice(labels: u8, value: i32) -> Cell {
    Cell {
        kind: CellKind::Choice { labels },
        value,
        curve: TurnCurve::choice(3),
    }
}

fn turn(encoder: u8, counts: i32) -> ControlEvent {
    ControlEvent::turn(Control::Data(encoder), counts, false, false)
}

fn key(control: Control, bits: u8) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(bits))
}

/// A knob at rest swallows its first counts (the stock dead zone); wake it.
fn awake(page: &mut CellPage, cells: &Fake, encoder: u8) {
    for _ in 0..8 {
        page.handle(0, &turn(encoder, 1), cells);
        page.handle(0, &turn(encoder, -1), cells);
    }
}

#[test]
fn encoders_a_to_d_turn_the_cells_of_the_page() {
    let cells = Fake((0..4).map(|i| number(0, 16, i)).collect());
    let mut page = CellPage::new();
    for encoder in 0..4u8 {
        awake(&mut page, &cells, encoder);
    }
    let r = page.handle(0, &turn(2, 1), &cells);
    assert_eq!(r, CellAction::Changed { cell: 2, value: 3 });
}

#[test]
fn encoders_without_a_cell_are_consumed_even_when_cells_change() {
    let mut cells = Fake(vec![number(0, 16, 0), number(0, 16, 0)]);
    let mut page = CellPage::new();
    assert_eq!(page.handle(0, &turn(5, 1), &cells), CellAction::Consumed);
    assert_eq!(page.handle(0, &turn(3, 1), &cells), CellAction::Consumed);
    cells.0.push(number(0, 16, 0));
    cells.0.push(number(0, 16, 0));
    awake(&mut page, &cells, 3);
    assert_eq!(
        page.handle(0, &turn(3, 1), &cells),
        CellAction::Changed { cell: 3, value: 1 }
    );
}

#[test]
fn the_behaviour_stores_no_value_and_takes_the_range_per_event() {
    let mut cells = Fake(vec![number(0, 3, 3)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    assert_eq!(page.handle(0, &turn(0, 1), &cells), CellAction::Consumed);
    cells.0[0] = number(0, 9, 3);
    assert_eq!(
        page.handle(0, &turn(0, 1), &cells),
        CellAction::Changed { cell: 0, value: 4 }
    );
    // a refused write: the caller shows the old value again, the next turn starts from it
    assert_eq!(
        page.handle(0, &turn(0, 1), &cells),
        CellAction::Changed { cell: 0, value: 4 }
    );
}

#[test]
fn a_small_range_moves_one_step_per_detent_however_fast() {
    let cells = Fake(vec![number(0, 16, 8)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    let mut value = 8;
    for _ in 0..6 {
        // fast turning: events follow each other with no settle tick between them
        match page.handle(0, &turn(0, 1), &Fake(vec![number(0, 16, value)])) {
            CellAction::Changed { value: v, .. } => {
                assert_eq!(v, value + 1);
                value = v;
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_choice_steps_once_per_few_detents_and_clamps() {
    let mut cells = Fake(vec![choice(4, 0)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    assert_eq!(page.handle(0, &turn(0, 1), &cells), CellAction::Consumed);
    assert_eq!(page.handle(0, &turn(0, 1), &cells), CellAction::Consumed);
    assert_eq!(
        page.handle(0, &turn(0, 1), &cells),
        CellAction::Changed { cell: 0, value: 1 }
    );
    cells.0[0] = choice(4, 3);
    for _ in 0..6 {
        assert_eq!(page.handle(0, &turn(0, 1), &cells), CellAction::Consumed);
    }
}

#[test]
fn a_pushed_turn_is_coarse() {
    let cells = Fake(vec![number(0, 16, 2)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    let pushed = ControlEvent::turn(Control::Data(0), 1, true, true);
    assert_eq!(
        page.handle(0, &pushed, &cells),
        CellAction::Changed { cell: 0, value: 6 }
    );
}

#[test]
fn the_cell_turned_last_shows_its_value_until_the_turning_ended() {
    let cells = Fake(vec![number(0, 16, 0), number(0, 16, 0)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 1);
    page.handle(0, &turn(1, 1), &cells);
    assert_eq!(page.peeked(0, cells.count()), Some(1));
    assert_eq!(
        page.peeked(blocks(VALUE_PEEK_MS - 100), cells.count()),
        Some(1)
    );
    assert_eq!(page.peeked(blocks(VALUE_PEEK_MS), cells.count()), None);
}

#[test]
fn a_turn_of_another_cell_moves_the_peek_and_the_time_carries() {
    let cells = Fake(vec![number(0, 16, 0), number(0, 16, 0)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    awake(&mut page, &cells, 1);
    page.handle(0, &turn(0, 1), &cells);
    let later = blocks(3000);
    page.handle(later, &turn(1, 1), &cells);
    assert_eq!(page.peeked(later, cells.count()), Some(1));
    // the peek of the new cell runs 4 s from its own turn
    assert_eq!(
        page.peeked(later + blocks(VALUE_PEEK_MS - 100), cells.count()),
        Some(1)
    );
    assert_eq!(
        page.peeked(later + blocks(VALUE_PEEK_MS), cells.count()),
        None
    );
}

fn eleven() -> Fake {
    Fake((0..11).map(|_| number(0, 16, 0)).collect())
}

#[test]
fn left_and_right_move_between_pages_of_four_and_stop_at_the_ends() {
    let cells = eleven();
    let mut page = CellPage::new();
    assert_eq!(CellPage::pages(11), 3);
    assert_eq!(
        page.handle(0, &key(Control::Left, EventFlags::DOWN), &cells),
        CellAction::Consumed
    );
    assert_eq!(
        page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells),
        CellAction::PageChanged
    );
    assert_eq!(page.page(cells.count()), 1);
    page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells);
    assert_eq!(
        page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells),
        CellAction::Consumed
    );
    assert_eq!(page.page(cells.count()), 2);
    // page 2 holds cells 8 to 10: encoder D has none
    assert_eq!(page.handle(0, &turn(3, 1), &cells), CellAction::Consumed);
}

#[test]
fn one_page_leaves_left_and_right_to_the_module() {
    let cells = Fake(vec![number(0, 16, 0); 4]);
    let mut page = CellPage::new();
    assert_eq!(
        page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells),
        CellAction::Unhandled
    );
}

#[test]
fn a_page_change_ends_the_peek_and_fewer_cells_pull_the_page_back() {
    let mut cells = eleven();
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    page.handle(0, &turn(0, 1), &cells);
    page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells);
    assert_eq!(page.peeked(0, cells.count()), None);
    page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells);
    cells.0.truncate(5);
    page.handle(0, &turn(7, 1), &cells);
    assert_eq!(page.page(cells.count()), 1);
}

#[test]
fn yes_no_and_page_are_the_modules_and_the_page_keys_too_by_default() {
    let cells = eleven();
    let mut page = CellPage::new();
    for control in [
        Control::Yes,
        Control::No,
        Control::Page(2),
        Control::Trig(1),
    ] {
        for bits in [
            EventFlags::DOWN,
            EventFlags::TAP,
            EventFlags::DOWN | EventFlags::REPEAT,
        ] {
            assert_eq!(
                page.handle(0, &key(control, bits), &cells),
                CellAction::Unhandled
            );
        }
    }
}

#[test]
fn with_page_keys_the_own_key_cycles_and_peeks_and_others_pass() {
    let cells = eleven();
    let mut page = CellPage::with_page_keys(1).unwrap();
    page.handle(0, &key(Control::Page(1), EventFlags::DOWN), &cells);
    assert_eq!(
        page.handle(0, &key(Control::Page(1), EventFlags::TAP), &cells),
        CellAction::PageKey(PeekAction::NextPage)
    );
    assert_eq!(
        page.handle(0, &key(Control::Page(3), EventFlags::DOWN), &cells),
        CellAction::Unhandled
    );
}

#[test]
fn chords_match_what_the_page_acts_on() {
    let cells = eleven();
    assert_chords(CellPage::CHORDS, ROLES, |e| {
        // a fresh page per event, awake: every turn is judged on its own
        let mut page = CellPage::new();
        awake(&mut page, &cells, 0);
        page.handle(0, e, &cells) != CellAction::Unhandled
    });
}

#[test]
fn chords_with_page_keys_match_too() {
    let cells = eleven();
    for own in [0u8, 4] {
        let chords = CellPage::with_page_keys(own).unwrap().chords();
        assert_chords(
            chords,
            &[
                Control::Up,
                Control::Yes,
                Control::Left,
                Control::Page(0),
                Control::Page(2),
                Control::Page(4),
                Control::Data(1),
            ],
            |e| {
                let mut page = CellPage::with_page_keys(own).unwrap();
                awake(&mut page, &cells, 1);
                let armed = key(Control::Page(own), EventFlags::DOWN);
                page.handle(0, &armed, &cells);
                page.handle(0, e, &cells) != CellAction::Unhandled
            },
        );
    }
}

#[test]
fn every_release_in_the_chords_has_its_press_taken_and_a_release_without_tap_is_no_tap() {
    let cells = eleven();
    let keys: Vec<Control> = ROLES.iter().copied().chain([Control::Page(2)]).collect();
    for own in [0u8, 4] {
        let chords = CellPage::with_page_keys(own).unwrap().chords();
        assert_releases_have_their_press(chords, &keys, |e| {
            CellPage::with_page_keys(own).unwrap().handle(0, e, &cells) != CellAction::Unhandled
        });
        // armed by its own press, a release without tap does not cycle
        assert_a_release_without_tap_is_no_tap(&keys, |e| {
            let mut page = CellPage::with_page_keys(own).unwrap();
            page.handle(0, &key(Control::Page(own), EventFlags::DOWN), &cells);
            !matches!(
                page.handle(0, e, &cells),
                CellAction::Unhandled | CellAction::Consumed
            )
        });
    }
    assert_releases_have_their_press(CellPage::CHORDS, &keys, |e| {
        CellPage::new().handle(0, e, &cells) != CellAction::Unhandled
    });
}

#[test]
fn a_knob_at_rest_answers_its_first_detent() {
    // from rest, with no `awake`
    let cells = Fake(vec![number(0, 16, 5)]);
    let mut page = CellPage::new();
    assert_eq!(
        page.handle(0, &turn(0, 1), &cells),
        CellAction::Changed { cell: 0, value: 6 }
    );
}

#[test]
fn a_two_state_switch_is_on_one_detent_right_and_off_one_left_from_rest() {
    let switch = |value| Cell {
        kind: CellKind::Choice { labels: 2 },
        value,
        curve: TurnCurve::switch(),
    };
    let mut page = CellPage::new();
    assert_eq!(
        page.handle(0, &turn(0, 1), &Fake(vec![switch(0)])),
        CellAction::Changed { cell: 0, value: 1 }
    );
    assert_eq!(
        page.handle(0, &turn(0, -1), &Fake(vec![switch(1)])),
        CellAction::Changed { cell: 0, value: 0 }
    );
}

#[test]
fn the_feel_is_read_per_event_so_the_range_can_pick_it() {
    // a density cell: 0 to 16 with a short track, 0 to 128 with a long one; the caller hands the curve for the range of the moment
    let cell = |max| Cell {
        kind: CellKind::Number { min: 0, max },
        value: 0,
        curve: if max <= 16 {
            TurnCurve::detent()
        } else {
            TurnCurve::choice(1)
        },
    };
    let mut page = CellPage::new();
    for max in [16, 128, 16] {
        assert_eq!(
            page.handle(0, &turn(0, 1), &Fake(vec![cell(max)])),
            CellAction::Changed { cell: 0, value: 1 }
        );
    }
}

#[test]
fn the_queries_follow_the_cells_that_are_there_now() {
    let cells = eleven();
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells);
    page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells);
    page.handle(0, &turn(0, 1), &cells);
    assert_eq!((page.page(11), page.peeked(0, 11)), (2, Some(8)));
    // the track changed under the open page: five cells, with no event through the page
    assert_eq!((page.page(5), page.peeked(0, 5)), (1, None));
    assert_eq!((page.page(0), page.peeked(0, 0)), (0, None));
}

#[test]
fn a_turn_of_no_counts_starts_no_peek() {
    let cells = Fake(vec![number(0, 16, 0)]);
    let mut page = CellPage::new();
    page.handle(0, &turn(0, 0), &cells);
    assert_eq!(page.peeked(0, cells.count()), None);
}

#[test]
fn fewer_cells_end_a_peek_of_a_cell_that_is_gone() {
    let mut cells = Fake((0..4).map(|_| number(0, 16, 0)).collect());
    let mut page = CellPage::new();
    awake(&mut page, &cells, 3);
    page.handle(0, &turn(3, 1), &cells);
    assert_eq!(page.peeked(0, cells.count()), Some(3));
    cells.0.truncate(2);
    page.handle(0, &key(Control::Yes, EventFlags::DOWN), &cells);
    assert_eq!(page.peeked(0, cells.count()), None);
}

#[test]
fn fewer_pages_end_the_peek_and_time_ends_the_new_ones() {
    let mut cells = eleven();
    let mut page = CellPage::new();
    page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells);
    page.handle(0, &key(Control::Right, EventFlags::DOWN), &cells);
    awake(&mut page, &cells, 2);
    assert_eq!(page.peeked(0, cells.count()), Some(10));
    cells.0.truncate(5);
    page.handle(0, &turn(0, 1), &cells);
    assert_eq!(page.page(cells.count()), 1);
    assert_eq!(page.peeked(blocks(VALUE_PEEK_MS), cells.count()), None);
}

#[test]
fn a_handled_left_or_right_press_takes_its_release_too() {
    let cells = eleven();
    let mut page = CellPage::new();
    for control in [Control::Left, Control::Right] {
        for bits in [0, EventFlags::TAP] {
            assert_eq!(
                page.handle(0, &key(control, bits), &cells),
                CellAction::Consumed
            );
        }
    }
    let one = Fake(vec![number(0, 16, 0)]);
    assert_eq!(
        page.handle(0, &key(Control::Right, 0), &one),
        CellAction::Unhandled
    );
}

#[test]
fn only_a_page_key_can_be_the_own_key() {
    assert!(CellPage::with_page_keys(PAGE_KEYS - 1).is_some());
    assert!(CellPage::with_page_keys(PAGE_KEYS).is_none());
    assert!(CellPage::with_page_keys(255).is_none());
}

#[test]
fn a_range_smaller_than_one_step_of_its_feel_is_refused_not_jumped() {
    // a stock role steps 256 words at a detent: a 0 to 15 cell would jump to its end on the first one
    let words = |min, max| Cell {
        kind: CellKind::Number { min, max },
        value: 0,
        curve: TurnCurve::placeholder(),
    };
    let mut page = CellPage::new();
    assert_eq!(
        page.handle(0, &turn(0, 1), &Fake(vec![words(0, 15)])),
        CellAction::BadRange { cell: 0 }
    );
    assert_eq!(page.peeked(0, 1), None, "a refused turn starts no peek");
    // a whole word range, a single value and an integer feel are fine
    assert!(!matches!(
        page.handle(0, &turn(0, 1), &Fake(vec![words(0, 256 * 16)])),
        CellAction::BadRange { .. }
    ));
    assert_eq!(
        page.handle(0, &turn(0, 1), &Fake(vec![words(7, 7)])),
        CellAction::Consumed
    );
    assert_eq!(
        page.handle(0, &turn(0, 1), &Fake(vec![number(0, 1, 0)])),
        CellAction::Changed { cell: 0, value: 1 }
    );
}
