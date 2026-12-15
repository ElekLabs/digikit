use super::*;

const R15: i32 = 15 << 8;
/// The device with `[digikit] id` 1: its stock row 0xcc is a class B row (3 counts a step), its row 0x32 class D (6 counts a step).
const DEVICE: u32 = 1;
const B_ROW: u32 = 0xcc;
const D_ROW: u32 = 0x32;

#[test]
fn a_row_takes_the_curve_of_its_stock_row_and_a_row_outside_the_table_has_none() {
    let mut s = Steps::new();
    s.set(3, 0, 127 << 8, DEVICE, B_ROW);
    // class B: the dead zone of 8 counts, then 3 counts a step (x256)
    for _ in 0..8 {
        assert_eq!(s.turn(3, 1, false, 0), Some(0));
    }
    assert_eq!(s.turn(3, 3, false, 0), Some(256));
    assert_eq!(s.turn(limits::PARAM_ROWS, 1, false, 0), None);
}

#[test]
fn the_class_decides_the_step() {
    // class D: 6 counts a step; the same 8 + 6 counts as a B row would give 1 step for 3
    let mut s = Steps::new();
    s.set(0, 0, 127 << 8, DEVICE, D_ROW);
    assert_eq!(s.turn(0, 8, false, 0), Some(0));
    assert_eq!(s.turn(0, 3, false, 0), Some(0));
    assert_eq!(s.turn(0, 3, false, 0), Some(256));
}

#[test]
fn a_row_the_device_files_do_not_know_steps_by_the_placeholder() {
    let mut s = Steps::new();
    s.set(0, 0, R15, 99, 0);
    assert_eq!(s.turn(0, 8, false, 0), Some(0));
    assert_eq!(s.turn(0, 2, false, 0), Some(2 * 256));
}

#[test]
fn set_gives_a_row_a_fresh_motion_and_settle_reports_the_end_of_a_turn() {
    let mut s = Steps::new();
    s.set(0, 0, R15, DEVICE, B_ROW);
    assert!(!s.settle());
    s.turn(0, 1, false, 0);
    for _ in 0..39 {
        assert!(!s.settle());
    }
    assert!(s.settle());
    s.turn(0, 1, false, 0);
    s.set(0, 0, R15, DEVICE, B_ROW);
    assert!(!s.settle());
}
