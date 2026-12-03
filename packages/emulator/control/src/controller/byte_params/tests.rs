use super::*;

#[test]
fn hex_decodes_bytes_and_refuses_bad_text() {
    assert_eq!(decode_hex("").unwrap(), Vec::<u8>::new());
    assert_eq!(decode_hex("00ff7A10").unwrap(), [0, 0xff, 0x7a, 0x10]);
    assert!(decode_hex("abc").is_err(), "odd length");
    assert!(decode_hex("zz").is_err(), "not hex");
    assert!(decode_hex("é1").is_err(), "not ASCII");
}
