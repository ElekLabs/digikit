use super::*;

#[test]
fn the_placeholder_is_one_unit_per_four_counts_for_both_parts() {
    let c = TurnCurve::placeholder();
    assert_eq!(c.part(false).delta(5), 2 * 256);
    assert_eq!(c.part(true).delta(5), 2 * 256);
    assert!(!c.nolock() && !c.x256());
}

#[test]
fn a_coarse_turn_reads_the_coarse_part() {
    let c = TurnCurve::new(
        false,
        false,
        TurnStep::new(256, 4, 256),
        TurnStep::new(256, 1, 1024),
    );
    assert_eq!(c.part(false).delta(1), 256);
    assert_eq!(c.part(true).delta(1), 1024);
}
