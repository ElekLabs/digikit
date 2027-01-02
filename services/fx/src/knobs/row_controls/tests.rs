use super::*;

fn controls() -> RowControls {
    // SAFETY: all-zero bytes are the start state
    unsafe { core::mem::zeroed() }
}

#[test]
fn an_arrival_makes_its_row_due_with_a_number_never_given_before() {
    let mut c = controls();
    c.arrive(1, 0b101);
    assert!(c.due(1) && !c.due(0));
    let first = c.take(1);
    assert_eq!(first & 0xff, 0b101);
    assert!(!c.due(1));
    c.arrive(1, 0b101);
    assert_ne!(c.take(1), first, "the same effect again jumps again");
}

#[test]
fn a_new_kit_makes_every_row_jump_and_the_same_kit_none() {
    let mut c = controls();
    c.follow(0x1000);
    let first: std::vec::Vec<u32> = (0..MAX_FX).map(|k| c.take(k)).collect();
    c.follow(0x1000);
    assert!((0..MAX_FX).all(|k| !c.due(k)));
    c.follow(0x2000);
    for (k, before) in first.iter().enumerate() {
        assert!(c.due(k));
        assert_ne!(c.take(k), *before);
    }
}
