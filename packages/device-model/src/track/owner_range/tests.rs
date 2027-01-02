use super::*;

fn range(first: u8, count: u8) -> Option<OwnerRange> {
    OwnerRange::new(first, count, PickedBy::Always)
}

#[test]
fn a_range_holds_one_or_more_numbers_up_to_255() {
    assert!(range(0, 0).is_none());
    assert!(range(250, 10).is_none());
    assert!(range(255, 2).is_none());
    assert_eq!(range(250, 6).unwrap().numbers().last(), Some(255));
}

#[test]
fn a_range_of_one_number_overlaps_only_what_holds_that_number() {
    let one = range(255, 1).unwrap();
    assert_eq!(one.numbers().collect::<Vec<_>>(), [255]);
    assert!(one.overlaps(&range(254, 2).unwrap()));
    assert!(!one.overlaps(&range(254, 1).unwrap()));
}
