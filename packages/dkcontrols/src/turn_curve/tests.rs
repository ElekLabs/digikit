use super::*;

#[test]
fn a_coarse_turn_reads_the_coarse_part_and_multiplier() {
    let c = TurnCurve::new(
        false,
        TurnStep::new(2, 3, 1, true),
        TurnStep::new(2, 3, 4, false),
        1,
        8,
    );
    assert_eq!(c.part(false).step(), 1);
    assert_eq!(c.part(true).step(), 4);
    assert_eq!((c.multiplier(false), c.multiplier(true)), (1, 8));
}

#[test]
fn a_curve_is_worth_one_word_per_unit_until_a_scale_is_set() {
    let c = TurnCurve::placeholder();
    assert_eq!(c.word_scale(), 1);
    assert_eq!(c.with_word_scale(256).word_scale(), 256);
}

#[test]
fn a_curve_in_integers_keeps_its_counts_and_leaves_its_steps_unscaled() {
    let stock = TurnCurve::new(
        false,
        TurnStep::new(0, 6, 1, true),
        TurnStep::new(0, 6, 4, true),
        1,
        8,
    );
    let plain = stock.in_integers();
    assert_eq!(stock.unit(), crate::ValueUnit::Words);
    assert_eq!(plain.unit(), crate::ValueUnit::Integer);
    assert!(!plain.part(false).x256() && !plain.part(true).x256());
    assert_eq!(plain.part(true).divisor(), 6);
    assert_eq!(plain.multiplier(true), 8);
    assert!(!plain.nolock());
}
