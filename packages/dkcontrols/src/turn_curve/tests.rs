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
