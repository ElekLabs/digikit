use super::{stock_action, StockCombo};
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use dkrt_sdk::keys;

fn chord(hold: u32, press: u32) -> KeyPair {
    KeyPair::new(hold as u8, KeyRange::single(press as u8))
}

#[test]
fn a_combination_is_taken_by_its_hold_key_and_a_shared_press_key() {
    let combo = StockCombo::new(KeyRange::new(2, 3), KeyRange::new(10, 2), 0, 1, 1);
    assert!(combo.taken_by(&chord(3, 11)));
    assert!(combo.taken_by(&KeyPair::new(4, KeyRange::new(11, 4))));
    assert!(!combo.taken_by(&chord(5, 11)), "another key held");
    assert!(!combo.taken_by(&chord(3, 12)), "another key pressed");
}

#[test]
fn a_device_with_no_table_takes_no_key_for_free() {
    assert_eq!(
        stock_action(0, &chord(keys::FUNC, keys::SETTINGS)),
        Some("UNKNOWN KEYS")
    );
}
