use super::stock_action;
use crate::platform::DeviceProfile;
use crate::profiles::ALL;
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use dkrt_sdk::keys;

fn chord(hold: u32, press: u32) -> KeyPair {
    KeyPair::new(hold as u8, KeyRange::single(press as u8))
}

/// What `keys` do on each device file, by the runtime id of its profile.
fn on_each(keys: KeyPair) -> impl Iterator<Item = (&'static DeviceProfile, Option<&'static str>)> {
    ALL.iter().map(move |d| (d, stock_action(d.id, &keys)))
}

#[test]
fn a_combination_is_named_on_each_device() {
    for (device, name) in on_each(chord(keys::FUNC, keys::SETTINGS)) {
        assert_eq!(name, Some("SAVE PROJECT"), "device {}", device.id);
    }
}

#[test]
fn keys_that_hold_another_key_or_press_another_are_free() {
    // TRK + SETTINGS: FUNC + SETTINGS saves, TRK + PLAY clears a preset, TRK + SETTINGS is nobody's
    for (device, name) in on_each(chord(keys::TRK, keys::SETTINGS)) {
        assert_eq!(name, None, "device {}", device.id);
    }
    // the pressed key alone is not enough: nothing on stock holds PLAY to press SETTINGS
    for (device, name) in on_each(chord(keys::PLAY, keys::SETTINGS)) {
        assert_eq!(name, None, "device {}", device.id);
    }
}

#[test]
fn a_group_is_taken_by_any_of_its_keys_held_or_pressed() {
    for (device, name) in on_each(chord(keys::TRK, keys::TRIG1 + 4)) {
        assert_eq!(name, Some("SELECT TRACK"), "device {}", device.id);
    }
    // the group of the track keys pressed under FUNC, as a binding names it
    let trigs = KeyPair::new(keys::FUNC as u8, KeyRange::new(keys::TRIG1 as u8, 16));
    for (device, name) in on_each(trigs) {
        assert_eq!(name, Some("MUTE TRACKS"), "device {}", device.id);
    }
    // a page key held: any of the group
    for (device, name) in on_each(chord(keys::FLTR, keys::PLAY)) {
        assert_eq!(name, Some("RESET PAGE"), "device {}", device.id);
    }
}

#[test]
fn a_device_with_no_table_has_no_stock_keys() {
    assert_eq!(stock_action(0, &chord(keys::FUNC, keys::SETTINGS)), None);
}
