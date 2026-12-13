use super::*;

/// The raw range 0 to 15 of an SMP-like row.
const R15: i32 = 15 << 8;

#[test]
fn a_small_range_steps_one_unit_per_detent() {
    assert_eq!(stepped(0, 1, 0, R15), 0x100);
    assert_eq!(stepped(0x100, -1, 0, R15), 0);
    assert_eq!(stepped(0x0500, 3, 0, R15), 0x0800);
}

#[test]
fn a_fast_turn_steps_in_proportion_to_its_delta() {
    assert_eq!(stepped(0, 5, 0, 127 << 8), 5 << 8);
    assert_eq!(stepped(0x2000, -3, 0, 127 << 8), 29 << 8);
}

#[test]
fn the_result_stays_in_the_declared_range() {
    assert_eq!(stepped(0x0f00, 4, 0, R15), 0x0f00);
    assert_eq!(stepped(0, -1, 0, R15), 0);
    assert_eq!(stepped(0, -1, -5 << 8, 5 << 8), -1 << 8);
    assert_eq!(stepped(0, i32::MAX, 0, R15), 0x0f00);
}

#[test]
fn a_value_outside_the_range_comes_back_in() {
    assert_eq!(stepped(0x4000, 1, 0, R15), 0x0f00);
}

#[test]
fn a_negative_halfword_keeps_its_sign() {
    assert_eq!(stepped(0xfe00, 2, -5 << 8, 5 << 8), 0);
}
