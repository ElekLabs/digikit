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
fn the_unit_and_the_dead_zone_follow_the_feel() {
    for digikit in [
        TurnCurve::detent(),
        TurnCurve::choice(3),
        TurnCurve::switch(),
    ] {
        assert_eq!(digikit.unit(), crate::ValueUnit::Integer);
        assert!(!digikit.dead_zone());
    }
    let stock = TurnCurve::placeholder();
    assert_eq!(stock.unit(), crate::ValueUnit::Words);
    assert!(stock.dead_zone());
}
