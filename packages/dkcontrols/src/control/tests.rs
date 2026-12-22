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

#[test]
fn a_control_round_trips_through_its_input_code() {
    for &role in crate::chord_walk::ROLES {
        let (kind, code) = role.input_code();
        assert_eq!(Control::from_input_code(kind, code), role, "{role:?}");
    }
}

#[test]
fn the_input_code_of_a_key_is_the_key_of_its_event() {
    // an event of key `code` has the role `from_key` gives: the chord and the event name one key
    for key in [
        keys::YES,
        keys::LEFT,
        keys::TRIG1,
        keys::TRIG16,
        keys::PAGE_TRIG,
        keys::ENC8,
    ] {
        assert_eq!(
            Control::from_key(key).input_code(),
            (dkrt_sdk::input::INPUT_KEY, key)
        );
    }
}

/// Every key of every role, with the indices a role has (the crate has no allocator).
fn keys() -> [Control; KEY_SLOTS] {
    let mut all = [Control::Other; KEY_SLOTS];
    let named = [
        Control::Up,
        Control::Down,
        Control::Left,
        Control::Right,
        Control::Yes,
        Control::No,
        Control::Func,
        Control::Settings,
        Control::LevelPush,
    ];
    all[..9].copy_from_slice(&named);
    for n in 0..16u8 {
        all[9 + n as usize] = Control::Trig(n);
    }
    for n in 0..6u8 {
        all[25 + n as usize] = Control::Page(n);
    }
    for n in 0..8u8 {
        all[31 + n as usize] = Control::EncoderClick(n);
    }
    all
}

#[test]
fn every_key_has_its_own_slot_inside_the_slot_count() {
    let mut seen = [false; KEY_SLOTS];
    for key in keys() {
        let slot = key.key_slot().expect("a key has a slot");
        assert!(slot < KEY_SLOTS, "{key:?}");
        assert!(!seen[slot], "{key:?} shares slot {slot}");
        seen[slot] = true;
    }
    assert!(seen.iter().all(|s| *s), "a slot has no key");
}

#[test]
fn a_turn_and_an_index_past_the_role_have_no_slot() {
    assert_eq!(Control::Level.key_slot(), None);
    assert_eq!(Control::Data(0).key_slot(), None);
    assert_eq!(Control::Trig(16).key_slot(), None);
    assert_eq!(Control::Page(6).key_slot(), None);
    assert_eq!(Control::EncoderClick(8).key_slot(), None);
}

#[test]
fn an_index_past_the_range_of_its_role_is_not_valid() {
    assert!(Control::Trig(15).is_valid() && !Control::Trig(16).is_valid());
    assert!(Control::Page(5).is_valid() && !Control::Page(6).is_valid());
    assert!(Control::EncoderClick(7).is_valid() && !Control::EncoderClick(8).is_valid());
    assert!(Control::Data(7).is_valid() && !Control::Data(8).is_valid());
    assert!(Control::Level.is_valid() && Control::Other.is_valid());
}
