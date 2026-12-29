use super::*;

#[test]
fn a_later_beat_is_ahead_and_an_earlier_one_behind() {
    assert_eq!(Beat::new(1600).advance_since(Beat::new(100)), 1500);
    assert_eq!(Beat::new(100).advance_since(Beat::new(1600)), -1500);
    assert_eq!(Beat::new(7).advance_since(Beat::new(7)), 0);
}

#[test]
fn the_advance_is_right_across_the_wrap_of_the_counter() {
    assert_eq!(Beat::new(10).advance_since(Beat::new(u32::MAX - 4)), 15);
    assert_eq!(Beat::new(u32::MAX - 4).advance_since(Beat::new(10)), -15);
}

#[test]
fn a_restart_from_zero_is_far_behind() {
    assert!(Beat::new(0).advance_since(Beat::new(233_838)) < 0);
}
