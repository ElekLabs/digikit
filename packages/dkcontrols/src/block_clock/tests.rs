use super::*;

#[test]
fn the_first_reading_only_starts_the_clock() {
    let mut clock = BlockClock::new();
    assert_eq!(clock.advance(1_000_000), 0);
    assert_eq!(clock.advance(1_000_000 + 1500), 1000);
}

#[test]
fn single_blocks_add_up_without_losing_a_millisecond() {
    let mut clock = BlockClock::new();
    clock.advance(0);
    let total: u32 = (1..=3000).map(|now| clock.advance(now)).sum();
    assert_eq!(total, 2000);
}

#[test]
fn a_wrapped_reading_is_the_unsigned_difference() {
    let mut clock = BlockClock::new();
    clock.advance(u32::MAX - 749);
    assert_eq!(clock.advance(750), 1000);
}
