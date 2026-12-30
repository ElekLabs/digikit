use super::*;
use std::vec::Vec;

const KNOBS: [u32; 6] = [1, 2, 4, 5, 6, 7];

fn all(places: &Places<'_>, count: usize) -> Vec<Option<Place>> {
    (0..count).map(|n| places.of(count, n, false)).collect()
}

#[test]
fn a_machine_that_fits_the_knobs_keeps_them_in_order() {
    let places = Places {
        knobs: &KNOBS,
        level_knob: Some(7),
        words: &[29, 30],
    };
    for count in 1..=KNOBS.len() {
        let knobs = Places {
            words: &[],
            ..places
        };
        assert_eq!(all(&places, count), all(&knobs, count));
    }
}

#[test]
fn a_larger_machine_takes_the_words_before_the_level() {
    use Place::{Knob, Word};
    let places = Places {
        knobs: &KNOBS,
        level_knob: Some(7),
        words: &[29, 30],
    };
    let seven = [1, 2, 4, 5, 6].map(Knob).into_iter();
    let seven: Vec<_> = seven.chain([Word(29), Word(30)]).map(Some).collect();
    assert_eq!(all(&places, 7), seven);
    assert_eq!(places.of(8, 7, false), Some(Knob(7)));
    assert_eq!(places.of(9, 8, false), None);
}

#[test]
fn without_words_there_is_no_place_past_the_knobs() {
    let places = Places {
        knobs: &KNOBS,
        level_knob: Some(7),
        words: &[],
    };
    assert_eq!(places.of(7, 6, false), None);
}

#[test]
fn an_optional_parameter_never_takes_the_level() {
    let places = Places {
        knobs: &[1, 2, 3, 4, 5, 6, 7],
        level_knob: Some(7),
        words: &[],
    };
    assert_eq!(places.of(7, 6, false), Some(Place::Knob(7)));
    assert_eq!(places.of(7, 6, true), None);
    assert_eq!(places.of(7, 5, true), Some(Place::Knob(6)));
}
