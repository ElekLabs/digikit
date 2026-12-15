use super::*;
use crate::TurnCurve;

/// A turn of a fresh knob by the placeholder curve.
fn m(raw: i32, counts: i32, min: i32, max: i32) -> i32 {
    KnobMotion::new().turn(&TurnCurve::placeholder(), counts, false, raw, min, max)
}

/// The raw range 0 to 15 of an SMP-like row.
const R15: i32 = 15 << 8;

#[test]
fn a_single_count_steps_one_unit() {
    assert_eq!(m(0, 1, 0, R15), 0x100);
    assert_eq!(m(0x100, -1, 0, R15), 0);
    assert_eq!(m(0x0500, 3, 0, R15), 0x0600);
}

#[test]
fn a_fast_turn_steps_in_proportion_to_its_delta() {
    assert_eq!(m(0, 5, 0, 127 << 8), 2 << 8);
    assert_eq!(m(0x2000, -9, 0, 127 << 8), 29 << 8);
}

#[test]
fn the_result_stays_in_the_declared_range() {
    assert_eq!(m(0x0f00, 4, 0, R15), 0x0f00);
    assert_eq!(m(0, -1, 0, R15), 0);
    assert_eq!(m(0, -1, -5 << 8, 5 << 8), -1 << 8);
    assert_eq!(m(0, i32::MAX, 0, R15), 0x0f00);
}

#[test]
fn a_value_outside_the_range_comes_back_in() {
    assert_eq!(m(0x4000, 1, 0, R15), 0x0f00);
}

#[test]
fn a_negative_halfword_keeps_its_sign() {
    assert_eq!(m(0xfe00, 8, -5 << 8, 5 << 8), 0);
}

#[test]
fn a_fractional_word_steps_by_whole_units_from_its_raw_value() {
    // a CC or LFO set 0x0180 (1.5 units): one unit up is 2.5, one down 0.5, not the floored 1 and 0 steps
    assert_eq!(m(0x0180, 1, 0, R15), 0x0280);
    assert_eq!(m(0x0180, -1, 0, R15), 0x0080);
}

#[test]
fn a_zero_count_turn_changes_nothing() {
    assert_eq!(m(0x0180, 0, 0, R15), 0x0180);
    assert_eq!(m(0x0500, 0, 0, R15), 0x0500);
    assert_eq!(m(0xfe80, 0, -5 << 8, 5 << 8), -0x0180);
}

#[test]
fn a_range_to_the_ends_of_the_word_steps_without_wrapping() {
    assert_eq!(m(0x7e00, 8, -128 << 8, 127 << 8), 0x7f00);
    assert_eq!(m(-0x7f00, -8, -128 << 8, 127 << 8), -0x8000);
}

#[test]
fn a_coarse_turn_by_the_placeholder_steps_as_a_normal_one() {
    let mut k = KnobMotion::new();
    let c = TurnCurve::placeholder();
    assert_eq!(k.turn(&c, 5, true, 0, 0, R15), 2 << 8);
}

#[test]
fn a_new_knob_starts_at_rest_in_the_stock_bucket() {
    let k = KnobMotion::new();
    assert_eq!(k.bucket(), 48);
    assert_eq!(
        (k.stamp(), k.touch(), k.velocity(), k.residue()),
        (0, 0, 0, 0)
    );
}

#[test]
fn settle_is_false_at_rest_and_after_a_placeholder_turn() {
    let mut k = KnobMotion::new();
    assert!(!k.settle());
    k.turn(&TurnCurve::placeholder(), 3, false, 0, 0, R15);
    assert!(!k.settle());
}

#[test]
fn settle_reports_the_tick_the_countdown_reaches_zero() {
    let mut k = KnobMotion::new();
    k.stamp = 2;
    assert!(!k.settle());
    assert!(k.settle());
    assert!(!k.settle());
}
