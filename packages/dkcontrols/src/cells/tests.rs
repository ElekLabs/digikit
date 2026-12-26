use super::*;
use crate::ValueUnit;

fn number(min: i32, max: i32, curve: TurnCurve) -> Cell {
    Cell {
        kind: CellKind::Number { min, max },
        value: 0,
        curve,
    }
}

#[test]
fn a_number_spans_its_range_and_a_max_below_the_min_is_the_min() {
    assert_eq!(number(-5, 5, TurnCurve::per_count()).span(), (-5, 5));
    assert_eq!(number(3, 1, TurnCurve::per_count()).span(), (3, 3));
}

#[test]
fn a_choice_spans_its_labels_and_always_has_one() {
    let choice = |labels| Cell {
        kind: CellKind::Choice { labels },
        value: 0,
        curve: TurnCurve::per_count(),
    };
    assert_eq!(choice(4).span(), (0, 3));
    assert_eq!(choice(0).span(), (0, 0));
}

#[test]
fn a_range_smaller_than_one_step_of_its_unit_does_not_fit_unless_it_is_one_value() {
    let words = TurnCurve::stock_list();
    assert_eq!(words.unit(), ValueUnit::Words);
    assert!(!number(0, 15, words).fits());
    assert!(number(0, 256, words).fits());
    assert!(number(7, 7, words).fits());
    assert!(number(0, 1, TurnCurve::per_count()).fits());
}
