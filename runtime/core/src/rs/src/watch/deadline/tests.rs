use super::*;

#[test]
fn a_deadline_is_due_at_its_block_and_after() {
    let d = Deadline::after(100, 1500);
    assert!(!d.is_due(1599));
    assert!(d.is_due(1600));
    assert!(d.is_due(5000));
}

#[test]
fn a_deadline_across_the_wrap_is_due_on_the_far_side() {
    let d = Deadline::after(u32::MAX - 10, 20);
    assert!(!d.is_due(u32::MAX));
    assert!(!d.is_due(8));
    assert!(d.is_due(9));
}
