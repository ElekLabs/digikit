extern crate std;
use super::*;
use crate::chord_walk::{assert_chords, ROLES};
use crate::{Cell, TurnCurve};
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
        page.handle(&turn(encoder, 1), cells);
        page.handle(&turn(encoder, -1), cells);
    }
}

#[test]
fn encoders_a_to_d_turn_the_cells_of_the_page() {
    let cells = Fake((0..4).map(|i| number(0, 16, i)).collect());
    let mut page = CellPage::new();
    for encoder in 0..4u8 {
        awake(&mut page, &cells, encoder);
    }
    let r = page.handle(&turn(2, 1), &cells);
    assert_eq!(r, CellAction::Changed { cell: 2, value: 3 });
}

#[test]
fn encoders_without_a_cell_are_consumed_even_when_cells_change() {
    let mut cells = Fake(vec![number(0, 16, 0), number(0, 16, 0)]);
    let mut page = CellPage::new();
    assert_eq!(page.handle(&turn(5, 1), &cells), CellAction::Consumed);
    assert_eq!(page.handle(&turn(3, 1), &cells), CellAction::Consumed);
    cells.0.push(number(0, 16, 0));
    cells.0.push(number(0, 16, 0));
    awake(&mut page, &cells, 3);
    assert_eq!(
        page.handle(&turn(3, 1), &cells),
        CellAction::Changed { cell: 3, value: 1 }
    );
}

#[test]
fn the_behaviour_stores_no_value_and_takes_the_range_per_event() {
    let mut cells = Fake(vec![number(0, 3, 3)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    assert_eq!(page.handle(&turn(0, 1), &cells), CellAction::Consumed);
    cells.0[0] = number(0, 9, 3);
    assert_eq!(
        page.handle(&turn(0, 1), &cells),
        CellAction::Changed { cell: 0, value: 4 }
    );
    // a refused write: the caller shows the old value again, the next turn starts from it
    assert_eq!(
        page.handle(&turn(0, 1), &cells),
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
        match page.handle(&turn(0, 1), &Fake(vec![number(0, 16, value)])) {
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
    assert_eq!(page.handle(&turn(0, 1), &cells), CellAction::Consumed);
    assert_eq!(page.handle(&turn(0, 1), &cells), CellAction::Consumed);
    assert_eq!(
        page.handle(&turn(0, 1), &cells),
        CellAction::Changed { cell: 0, value: 1 }
    );
    cells.0[0] = choice(4, 3);
    for _ in 0..6 {
        assert_eq!(page.handle(&turn(0, 1), &cells), CellAction::Consumed);
    }
}

#[test]
fn a_pushed_turn_is_coarse() {
    let cells = Fake(vec![number(0, 16, 2)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    let pushed = ControlEvent::turn(Control::Data(0), 1, true, true);
    assert_eq!(
        page.handle(&pushed, &cells),
        CellAction::Changed { cell: 0, value: 6 }
    );
}

#[test]
fn the_cell_turned_last_shows_its_value_until_the_turning_ended() {
    let cells = Fake(vec![number(0, 16, 0), number(0, 16, 0)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 1);
    page.handle(&turn(1, 1), &cells);
    assert_eq!(page.peeked(), Some(1));
    page.tick(VALUE_PEEK_MS - 100);
    assert_eq!(page.peeked(), Some(1));
    page.tick(100);
    assert_eq!(page.peeked(), None);
}

#[test]
fn a_turn_of_another_cell_moves_the_peek_and_the_time_carries() {
    let cells = Fake(vec![number(0, 16, 0), number(0, 16, 0)]);
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    awake(&mut page, &cells, 1);
    page.handle(&turn(0, 1), &cells);
    page.tick(3000);
    page.handle(&turn(1, 1), &cells);
    assert_eq!(page.peeked(), Some(1));
    page.tick(30);
    page.tick(70);
    // one whole settle step from two part steps
    page.tick(VALUE_PEEK_MS - 100);
    assert_eq!(page.peeked(), None);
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
        page.handle(&key(Control::Left, EventFlags::DOWN), &cells),
        CellAction::Consumed
    );
    assert_eq!(
        page.handle(&key(Control::Right, EventFlags::DOWN), &cells),
        CellAction::PageChanged
    );
    assert_eq!(page.page(), 1);
    page.handle(&key(Control::Right, EventFlags::DOWN), &cells);
    assert_eq!(
        page.handle(&key(Control::Right, EventFlags::DOWN), &cells),
        CellAction::Consumed
    );
    assert_eq!(page.page(), 2);
    // page 2 holds cells 8 to 10: encoder D has none
    assert_eq!(page.handle(&turn(3, 1), &cells), CellAction::Consumed);
}

#[test]
fn one_page_leaves_left_and_right_to_the_module() {
    let cells = Fake(vec![number(0, 16, 0); 4]);
    let mut page = CellPage::new();
    assert_eq!(
        page.handle(&key(Control::Right, EventFlags::DOWN), &cells),
        CellAction::Unhandled
    );
}

#[test]
fn a_page_change_ends_the_peek_and_fewer_cells_pull_the_page_back() {
    let mut cells = eleven();
    let mut page = CellPage::new();
    awake(&mut page, &cells, 0);
    page.handle(&turn(0, 1), &cells);
    page.handle(&key(Control::Right, EventFlags::DOWN), &cells);
    assert_eq!(page.peeked(), None);
    page.handle(&key(Control::Right, EventFlags::DOWN), &cells);
    cells.0.truncate(5);
    page.handle(&turn(7, 1), &cells);
    assert_eq!(page.page(), 1);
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
                page.handle(&key(control, bits), &cells),
                CellAction::Unhandled
            );
        }
    }
}

#[test]
fn with_page_keys_the_own_key_cycles_and_peeks_and_others_pass() {
    let cells = eleven();
    let mut page = CellPage::with_page_keys(1).unwrap();
    page.handle(&key(Control::Page(1), EventFlags::DOWN), &cells);
    assert_eq!(
        page.handle(&key(Control::Page(1), EventFlags::TAP), &cells),
        CellAction::PageKey(PeekAction::NextPage)
    );
    assert_eq!(
        page.handle(&key(Control::Page(3), EventFlags::DOWN), &cells),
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
        page.handle(e, &cells) != CellAction::Unhandled
    });
}

#[test]
fn chords_with_page_keys_match_too() {
    let cells = eleven();
    assert_chords(
        CellPage::CHORDS_WITH_PAGE_KEYS,
        &[
            Control::Up,
            Control::Yes,
            Control::Left,
            Control::Page(0),
            Control::Data(1),
        ],
        |e| {
            let mut page = CellPage::with_page_keys(0).unwrap();
            awake(&mut page, &cells, 1);
            let armed = key(Control::Page(0), EventFlags::DOWN);
            page.handle(&armed, &cells);
            page.handle(e, &cells) != CellAction::Unhandled
        },
    );
}

#[test]
fn a_turn_of_no_counts_starts_no_peek() {
    let cells = Fake(vec![number(0, 16, 0)]);
    let mut page = CellPage::new();
    page.handle(&turn(0, 0), &cells);
    assert_eq!(page.peeked(), None);
}

#[test]
fn fewer_cells_end_a_peek_of_a_cell_that_is_gone() {
    let mut cells = Fake((0..4).map(|_| number(0, 16, 0)).collect());
    let mut page = CellPage::new();
    awake(&mut page, &cells, 3);
    page.handle(&turn(3, 1), &cells);
    assert_eq!(page.peeked(), Some(3));
    cells.0.truncate(2);
    page.handle(&key(Control::Yes, EventFlags::DOWN), &cells);
    assert_eq!(page.peeked(), None);
}

#[test]
fn fewer_pages_end_the_peek_and_the_tick_ends_the_new_ones() {
    let mut cells = eleven();
    let mut page = CellPage::new();
    page.handle(&key(Control::Right, EventFlags::DOWN), &cells);
    page.handle(&key(Control::Right, EventFlags::DOWN), &cells);
    awake(&mut page, &cells, 2);
    assert_eq!(page.peeked(), Some(10));
    cells.0.truncate(5);
    page.handle(&turn(0, 1), &cells);
    assert_eq!(page.page(), 1);
    page.tick(VALUE_PEEK_MS);
    assert_eq!(page.peeked(), None);
}

#[test]
fn a_handled_left_or_right_press_takes_its_release_too() {
    let cells = eleven();
    let mut page = CellPage::new();
    for control in [Control::Left, Control::Right] {
        for bits in [0, EventFlags::TAP] {
            assert_eq!(
                page.handle(&key(control, bits), &cells),
                CellAction::Consumed
            );
        }
    }
    let one = Fake(vec![number(0, 16, 0)]);
    assert_eq!(
        page.handle(&key(Control::Right, 0), &one),
        CellAction::Unhandled
    );
}

#[test]
fn only_a_page_key_can_be_the_own_key() {
    assert!(CellPage::with_page_keys(PAGE_KEYS - 1).is_some());
    assert!(CellPage::with_page_keys(PAGE_KEYS).is_none());
    assert!(CellPage::with_page_keys(255).is_none());
}
