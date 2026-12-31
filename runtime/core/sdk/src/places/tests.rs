use super::*;

/// The Digitakt II: six knob positions, the last one the level's, and two words.
fn dt2() -> Places<'static> {
    Places::new(&[1, 2, 4, 5, 6, 7], Some(7), &[29, 30])
}

fn take<const N: usize>(mut places: Places<'_>, keeps: [bool; N]) -> [Option<Place>; N] {
    keeps.map(|k| places.take(k))
}

#[test]
fn parameters_take_the_knobs_in_order_then_the_words() {
    use Place::{Knob, Word};
    assert_eq!(
        take(dt2(), [false; 9]),
        [
            Some(Knob(1)),
            Some(Knob(2)),
            Some(Knob(4)),
            Some(Knob(5)),
            Some(Knob(6)),
            Some(Knob(7)),
            Some(Word(29)),
            Some(Word(30)),
            None
        ]
    );
}

#[test]
fn one_that_keeps_the_level_passes_its_knob_by_and_moves_none_before_it() {
    use Place::{Knob, Word};
    let mut places = dt2();
    let five = [false; 5].map(|k| places.take(k));
    assert_eq!(five, take(dt2(), [false; 5]));
    assert_eq!(places.take(true), Some(Word(29)));
    // the level's knob is still free for one that may have it
    assert_eq!(places.take(false), Some(Knob(7)));
    assert_eq!(places.take(true), Some(Word(30)));
    assert_eq!(places.take(true), None);
}

#[test]
fn without_a_level_knob_every_knob_is_free() {
    let syntakt = Places::new(&[1, 2, 3, 4, 5, 6, 7], None, &[]);
    assert_eq!(take(syntakt, [true; 7])[6], Some(Place::Knob(7)));
}
