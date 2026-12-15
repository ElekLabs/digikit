use super::Receiver;
use crate::{SubscriberSlot, ViewCookie, SLOTS};

#[test]
fn every_receiver_survives_its_word() {
    let slot = SubscriberSlot::new(SLOTS - 1).unwrap();
    let cookie = ViewCookie::from_raw(0x00be_ef03);
    for receiver in [
        Receiver::Firmware,
        Receiver::Subscriber(slot),
        Receiver::View(cookie),
        Receiver::Orphan,
    ] {
        assert_eq!(Receiver::from_word(receiver.to_word()), Some(receiver));
    }
}

#[test]
fn the_words_are_the_kind_in_the_top_byte_and_the_payload_below_it() {
    let slot = SubscriberSlot::new(5).unwrap();
    assert_eq!(Receiver::Firmware.to_word(), 1 << 24);
    assert_eq!(Receiver::Subscriber(slot).to_word(), 2 << 24 | 5);
    assert_eq!(
        Receiver::View(ViewCookie::from_raw(0x0102)).to_word(),
        3 << 24 | 0x0102
    );
    assert_eq!(Receiver::Orphan.to_word(), 4 << 24);
}

#[test]
fn the_word_zero_is_a_key_that_is_up_and_an_unknown_kind_has_no_receiver() {
    assert_eq!(Receiver::from_word(0), None);
    assert_eq!(Receiver::from_word(9 << 24), None);
    assert_eq!(Receiver::from_word(2 << 24 | SLOTS as u32), None);
}

#[test]
fn a_cookie_keeps_its_24_bits() {
    assert_eq!(ViewCookie::from_raw(0x0003_0201).raw(), 0x0003_0201);
    assert_eq!(ViewCookie::from_raw(0xff03_0201).raw(), 0x0003_0201);
}
