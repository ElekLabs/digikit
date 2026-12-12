use super::*;

#[test]
fn the_first_function_of_an_image_is_not_none() {
    let at_base = CallbackOffset::encode(0x4000, 0x4000);
    assert!(at_base.is_some(), "offset 0 is a callback");
    assert_eq!(at_base.word(), 1);
    assert_eq!(CallbackOffset::encode(0, 0x4000), CallbackOffset::NONE);
}

#[test]
fn a_word_decodes_to_what_encoded_it() {
    let c = CallbackOffset::encode(0x4010, 0x4000);
    assert_eq!(CallbackOffset::decode(c.word()), c);
    assert!(!CallbackOffset::NONE.is_some());
}

#[test]
fn a_callback_past_the_image_is_outside() {
    let size = 0x100;
    assert!(!CallbackOffset::encode(0x4000 + 0xff, 0x4000).outside(size));
    assert!(CallbackOffset::encode(0x4000 + 0x100, 0x4000).outside(size));
}
