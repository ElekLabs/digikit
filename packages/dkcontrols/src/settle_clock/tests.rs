use super::*;

#[test]
fn a_partial_period_carries_to_the_next_call() {
    let mut c = SettleClock::new();
    assert_eq!(c.advance(60), 0);
    assert_eq!(c.advance(60), 1);
    assert_eq!(c.advance(79), 0);
    assert_eq!(c.advance(1), 1);
}

#[test]
fn several_periods_due_at_once_are_all_returned() {
    let mut c = SettleClock::new();
    assert_eq!(c.advance(350), 3);
    assert_eq!(c.advance(50), 1);
}

#[test]
fn the_largest_elapsed_time_saturates_without_wrapping() {
    let mut c = SettleClock::new();
    c.advance(99);
    assert_eq!(c.advance(u32::MAX), u32::MAX / 100);
}
