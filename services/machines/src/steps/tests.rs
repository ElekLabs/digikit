use super::*;

const R15: i32 = 15 << 8;

#[test]
fn a_turn_steps_by_the_rows_range_and_a_row_outside_the_table_has_none() {
    let mut s = Steps::new();
    s.set(3, 0, R15);
    assert_eq!(s.turn(3, 5, false, 0), Some(2 << 8));
    assert_eq!(s.turn(3, 1, true, 0x0f00), Some(0x0f00));
    assert_eq!(s.turn(limits::PARAM_ROWS, 1, false, 0), None);
}

#[test]
fn set_gives_a_row_a_fresh_motion_and_settle_stays_quiet_with_the_placeholder() {
    let mut s = Steps::new();
    s.set(0, 0, R15);
    s.turn(0, 4, false, 0);
    assert!(!s.settle());
}
