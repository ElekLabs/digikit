use super::*;
use crate::EventFlags;
use dkrt_sdk::input::{INPUT_ENCODER, INPUT_ENCODER_LEVEL, INPUT_KEY};

#[test]
fn a_key_takes_its_role_and_the_firmware_flags() {
    let down = control_event(INPUT_KEY, keys::LEFT, 1, 0, false).unwrap();
    assert_eq!(down.control(), Control::Left);
    assert!(down.down());
    let tap = control_event(INPUT_KEY, keys::NO, u32::from(EventFlags::TAP), 0, false).unwrap();
    assert!(tap.tap());
}

#[test]
fn numbered_keys_map_to_their_index() {
    assert_eq!(control_of_key(keys::PAGE_TRIG), Control::Page(0));
    assert_eq!(control_of_key(keys::MOD), Control::Page(5));
    assert_eq!(control_of_key(keys::TRIG1 + 15), Control::Trig(15));
    assert_eq!(control_of_key(keys::ENC1 + 7), Control::EncoderClick(7));
    assert_eq!(control_of_key(keys::PLAY), Control::Other);
}

#[test]
fn a_turn_is_the_level_encoder_or_a_data_encoder() {
    let level = control_event(INPUT_ENCODER, INPUT_ENCODER_LEVEL, 0, -3, true).unwrap();
    assert_eq!(
        (level.control(), level.delta(), level.pushed()),
        (Control::Level, -3, true)
    );
    let data = control_event(INPUT_ENCODER, 2, 0, 5, false).unwrap();
    assert_eq!((data.control(), data.delta()), (Control::Data(2), 5));
    assert!(control_event(INPUT_ENCODER, 9, 0, 1, false).is_none());
    assert!(control_event(7, 0, 0, 0, false).is_none());
}
