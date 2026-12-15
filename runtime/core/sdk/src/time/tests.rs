use super::*;

#[test]
fn three_blocks_are_two_milliseconds() {
    assert_eq!(blocks_to_ms(BLOCKS_PER_SECOND), 1000);
    assert_eq!(blocks_to_ms(3), 2);
    assert_eq!(blocks_to_ms(2), 0);
}

#[test]
fn the_difference_of_two_wrapping_readings_converts() {
    let (a, b) = (u32::MAX - 2, 147u32);
    assert_eq!(blocks_to_ms(b.wrapping_sub(a)), blocks_to_ms(150));
}
