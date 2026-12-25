use super::KeyText;
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use dkrt_sdk::keys;

fn text(hold: u32, press: KeyRange) -> KeyText {
    KeyText::of(&KeyPair::new(hold as u8, press))
}

#[test]
fn a_hold_and_a_press_read_hold_plus_press() {
    let t = text(keys::FUNC, KeyRange::single(keys::LEFT as u8));
    assert_eq!(t.as_str(), "FUNC+LEFT");
}

#[test]
fn numbered_keys_of_a_range_read_as_one_name_and_two_numbers() {
    let t = text(keys::TRK, KeyRange::new(keys::TRIG1 as u8, 16));
    assert_eq!(t.as_str(), "TRK+TRIG1-16");
    let t = text(keys::FUNC, KeyRange::new(keys::ENC1 as u8, 8));
    assert_eq!(t.as_str(), "FUNC+ENC1-8");
}

#[test]
fn other_ranges_read_first_to_last() {
    let t = text(keys::FUNC, KeyRange::new(keys::YES as u8, 3));
    assert_eq!(t.as_str(), "FUNC+YES-NO");
}

#[test]
fn no_hold_key_shows_the_press_alone() {
    let t = text(0, KeyRange::single(keys::PLAY as u8));
    assert_eq!(t.as_str(), "PLAY");
}
