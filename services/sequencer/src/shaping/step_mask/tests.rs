use super::StepMask;

#[test]
fn a_set_bit_plays_and_a_clear_bit_rests() {
    let mut bits = [0xffu8; 16];
    bits[0] = 0b1111_1101;
    assert!(StepMask::new(bits, 0).plays(0));
    assert!(!StepMask::new(bits, 0).plays(1));
    assert!(StepMask::new(bits, 0).plays(2));
}

#[test]
fn a_list_reduces_the_step_before_the_bit_is_read() {
    let mut bits = [0xffu8; 16];
    bits[0] = 0b1111_1110; // step 0 rests
    assert!(
        !StepMask::new(bits, 6).plays(6),
        "step 6 of a list of 6 is the position 0"
    );
    assert!(!StepMask::new(bits, 6).plays(12));
    assert!(StepMask::new(bits, 6).plays(7));
}

#[test]
fn a_step_past_the_mask_plays() {
    assert!(StepMask::new([0; 16], 0).plays(128));
}
