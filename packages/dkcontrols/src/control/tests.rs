use super::*;
use dkrt_sdk::keys;

#[test]
fn a_key_maps_to_its_role() {
    assert_eq!(Control::from_key(keys::YES), Control::Yes);
    assert_eq!(Control::from_key(keys::LEVEL_PUSH), Control::LevelPush);
    assert_eq!(Control::from_key(keys::TRIG1), Control::Trig(0));
    assert_eq!(Control::from_key(keys::TRIG16), Control::Trig(15));
    assert_eq!(Control::from_key(keys::PAGE_TRIG), Control::Page(0));
    assert_eq!(Control::from_key(keys::MOD), Control::Page(5));
    assert_eq!(Control::from_key(keys::ENC1), Control::EncoderClick(0));
    assert_eq!(Control::from_key(keys::ENC8), Control::EncoderClick(7));
}

#[test]
fn a_key_without_a_role_is_other() {
    for key in [keys::NONE, keys::PLAY, keys::PAGE, 200] {
        assert_eq!(Control::from_key(key), Control::Other);
    }
}

#[test]
fn an_encoder_number_maps_to_a_turn_control() {
    assert_eq!(Control::from_encoder(0), Some(Control::Data(0)));
    assert_eq!(Control::from_encoder(7), Some(Control::Data(7)));
    assert_eq!(
        Control::from_encoder(dkrt_sdk::input::INPUT_ENCODER_LEVEL),
        Some(Control::Level)
    );
    assert_eq!(Control::from_encoder(9), None);
}
