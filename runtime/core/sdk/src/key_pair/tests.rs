use super::KeyPair;
use crate::key_range::KeyRange;

#[test]
fn a_pair_clashes_with_the_same_hold_key_and_a_shared_press_key() {
    let group = KeyPair::new(12, KeyRange::new(25, 16));
    assert!(group.clashes(&KeyPair::new(12, KeyRange::single(30))));
    assert!(!group.clashes(&KeyPair::new(12, KeyRange::single(41))));
    assert!(
        !group.clashes(&KeyPair::new(13, KeyRange::single(30))),
        "another hold key"
    );
}

#[test]
fn the_hold_key_may_not_be_in_the_press_range() {
    assert!(KeyPair::new(12, KeyRange::new(25, 16)).is_valid());
    assert!(!KeyPair::new(30, KeyRange::new(25, 16)).is_valid());
    assert!(!KeyPair::new(0, KeyRange::single(5)).is_valid());
    assert!(!KeyPair::new(5, KeyRange::none()).is_valid());
}

#[test]
fn a_press_completes_the_pair_only_while_the_hold_key_is_down() {
    let pair = KeyPair::new(12, KeyRange::new(25, 16));
    assert_eq!(pair.completed_by(27, |k| k == 12), Some(2));
    assert_eq!(pair.completed_by(27, |_| false), None);
    assert_eq!(pair.completed_by(41, |k| k == 12), None);
}
