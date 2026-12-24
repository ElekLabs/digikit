use super::plays;

#[test]
fn a_set_bit_plays_and_a_clear_bit_rests() {
    let mut bits = [0xffu8; 16];
    bits[0] = 0b1111_1101;
    assert!(plays(&bits, 0, 0));
    assert!(!plays(&bits, 0, 1));
    assert!(plays(&bits, 0, 2));
}

#[test]
fn a_list_reduces_the_step_before_the_bit_is_read() {
    let mut bits = [0xffu8; 16];
    bits[0] = 0b1111_1110; // step 0 rests
    assert!(
        !plays(&bits, 6, 6),
        "step 6 of a list of 6 is the position 0"
    );
    assert!(!plays(&bits, 6, 12));
    assert!(plays(&bits, 6, 7));
}

#[test]
fn a_step_past_the_mask_plays() {
    assert!(plays(&[0; 16], 0, 128));
}
