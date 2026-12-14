use super::*;

#[test]
fn a_frame_becomes_one_word_per_column_with_row_zero_in_bit_31() {
    // 3x2: row 0 = 1 0 1, row 1 = 0 1 1  ->  bits 101011, padded: 10101100 = 0xac
    assert_eq!(
        pack("t/g", 3, 2, "ac").unwrap(),
        [0x8000_0000, 0x4000_0000, 0xc000_0000]
    );
}

#[test]
fn the_last_row_is_bit_zero_and_a_taller_glyph_is_refused() {
    // 1x32 with only row 31 set
    assert_eq!(pack("t/g", 1, 32, "00000001").unwrap(), [1]);
    let e = pack("t/tall", 1, 33, "0000000000").unwrap_err();
    assert!(e.0.contains("t/tall") && e.0.contains("at most 32"), "{e}");
}

#[test]
fn a_frame_of_the_wrong_length_is_refused() {
    assert!(pack("t/g", 3, 2, "acff").is_err());
}
