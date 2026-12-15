use super::*;

const UNIT: TurnStep = TurnStep::new(256, 4, 256);

#[test]
fn four_counts_are_one_step_and_each_further_four_one_more() {
    assert_eq!(UNIT.delta(1), 256);
    assert_eq!(UNIT.delta(4), 256);
    assert_eq!(UNIT.delta(5), 2 * 256);
    assert_eq!(UNIT.delta(-4), -256);
    assert_eq!(UNIT.delta(-9), -3 * 256);
    assert_eq!(UNIT.delta(0), 0);
}

#[test]
fn the_acceleration_scales_the_counts() {
    assert_eq!(TurnStep::new(512, 4, 256).delta(2), 256);
    assert_eq!(TurnStep::new(512, 4, 256).delta(3), 2 * 256);
}

#[test]
fn the_largest_event_saturates_without_wrapping() {
    assert!(UNIT.delta(i32::MAX) > 0);
    assert!(UNIT.delta(i32::MIN) < 0);
}
