use super::fake::FakeRows;
use super::*;

fn index(rows: &FakeRows) -> KnobIndex {
    let mut index = KnobIndex::new();
    index.build(rows, |owner| owner != 9);
    index
}

fn walk(index: &KnobIndex, rows: &FakeRows) -> Vec<Knob> {
    let mut all = vec![];
    let mut after = None;
    while let Some(knob) = index.next(rows, after) {
        all.push(knob);
        after = Some(knob);
    }
    all
}

#[test]
fn the_knobs_are_listed_in_the_order_of_their_names_once_each() {
    let mut rows = FakeRows::new();
    rows.add(2, 7, 0, 10);
    rows.add(1, 30, 0, 10);
    rows.add(2, 3, 0, 10);
    rows.add(2, 7, 0, 10);
    let index = index(&rows);
    assert_eq!(
        walk(&index, &rows),
        [Knob::new(1, 30), Knob::new(2, 3), Knob::new(2, 7)]
    );
}

#[test]
fn of_two_rows_of_a_knob_the_wider_range_stays() {
    let mut rows = FakeRows::new();
    let narrow = rows.add(1, 5, 0, 100);
    let wide = rows.add(1, 5, 0, 200);
    rows.add(1, 5, 50, 90);
    assert_eq!(index(&rows).code(&rows, Knob::new(1, 5)), Some(wide));
    assert_ne!(wide, narrow);
}

#[test]
fn a_row_of_an_owner_that_is_no_sound_or_without_a_place_is_no_knob() {
    let mut rows = FakeRows::new();
    rows.add(9, 1, 0, 1);
    rows.add(1, u32::MAX, 0, 1);
    rows.add(u32::MAX, 1, 0, 1);
    let index = index(&rows);
    assert!(index.is_empty());
    assert_eq!(index.code(&rows, Knob::new(9, 1)), None);
}

#[test]
fn a_knob_that_is_gone_still_has_a_next_one() {
    let mut rows = FakeRows::new();
    rows.add(1, 1, 0, 1);
    rows.add(3, 1, 0, 1);
    let index = index(&rows);
    assert_eq!(
        index.next(&rows, Some(Knob::new(2, 0))),
        Some(Knob::new(3, 1))
    );
    assert_eq!(index.next(&rows, Some(Knob::new(3, 1))), None);
}
