use super::KeyRange;
use crate::DEV_KEYS as KEY_SLOTS;

#[test]
fn a_key_is_in_a_range_at_its_place() {
    let r = KeyRange::new(25, 16);
    assert_eq!(r.contains(25), Some(0));
    assert_eq!(r.contains(40), Some(15));
    assert_eq!(r.contains(41), None);
    assert_eq!(r.contains(24), None);
    assert_eq!(KeyRange::single(7).contains(7), Some(0));
    assert_eq!(KeyRange::single(7).contains(8), None);
    assert_eq!(KeyRange::none().contains(0), None);
}

#[test]
fn ranges_overlap_when_they_share_a_key() {
    let a = KeyRange::new(10, 4); // 10..=13
    assert!(a.overlaps(&KeyRange::single(13)));
    assert!(!a.overlaps(&KeyRange::single(14)));
    assert!(a.overlaps(&KeyRange::new(13, 5)));
    assert!(!a.overlaps(&KeyRange::new(14, 5)));
    assert!(!a.overlaps(&KeyRange::new(1, 9)));
    assert!(a.overlaps(&KeyRange::new(1, 10)));
    assert!(
        !a.overlaps(&KeyRange::none()) && !KeyRange::none().overlaps(&a),
        "an empty range shares no key"
    );
}

#[test]
fn a_valid_range_stays_inside_the_key_table() {
    assert!(KeyRange::single(1).is_valid());
    assert!(KeyRange::new(1, (KEY_SLOTS - 1) as u8).is_valid());
    assert!(
        !KeyRange::new(1, KEY_SLOTS as u8).is_valid(),
        "past the table"
    );
    assert!(!KeyRange::single(0).is_valid(), "DK_KEY_NONE");
    assert!(!KeyRange::new(5, 0).is_valid(), "empty");
    assert!(!KeyRange::single(KEY_SLOTS as u8).is_valid());
}

#[test]
fn the_index_names_the_key() {
    let r = KeyRange::new(25, 3);
    assert_eq!(r.key(2), Some(27));
    assert_eq!(r.key(3), None);
}
