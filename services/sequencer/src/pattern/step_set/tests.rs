use super::*;

#[test]
fn steps_are_bit_s_mod_8_of_byte_s_div_8() {
    let set = StepSet::default().with(0).with(127);
    assert_eq!(set.bytes()[0], 1);
    assert_eq!(set.bytes()[15], 0x80);
    assert!(set.has(0) && set.has(127) && !set.has(5));
    assert_eq!(set.with(128), set, "a step past the table adds nothing");
    assert!(!StepSet::from_bytes([0xff; 16]).has(128));
}

#[test]
fn below_covers_the_first_steps() {
    assert!(StepSet::below(0).is_empty());
    assert_eq!(StepSet::below(3).bytes()[0], 0b111);
    assert_eq!(StepSet::below(128).bytes(), [0xff; 16]);
    assert_eq!(StepSet::below(500).bytes(), [0xff; 16]);
}

#[test]
fn the_operations_work_a_step_at_a_time() {
    let a = StepSet::default().with(1).with(2);
    let b = StepSet::default().with(2).with(3);
    assert_eq!(a.and(&b), StepSet::default().with(2));
    assert_eq!(a.or(&b), StepSet::default().with(1).with(2).with(3));
    assert_eq!(a.without(&b), StepSet::default().with(1));
}
