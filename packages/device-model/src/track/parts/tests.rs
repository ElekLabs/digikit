use super::super::{Kind, OwnerRange, PickedBy};
use super::*;

const DIGITAL: &[Kind] = &[Kind::Digital];
const FILTER: &[OwnerRange] = &[
    OwnerRange::new(7, 6, PickedBy::Filter).unwrap(),
    OwnerRange::new(15, 1, PickedBy::Always).unwrap(),
];
const AMP: &[OwnerRange] = &[OwnerRange::new(13, 1, PickedBy::Always).unwrap()];

#[test]
fn parts_that_share_an_owner_are_refused() {
    let wide = [OwnerRange::new(12, 2, PickedBy::Always).unwrap()];
    let two = [
        Part::new("track.filter", DIGITAL, FILTER, true),
        Part::new("track.amp", DIGITAL, &wide, true),
    ];
    assert_eq!(
        Parts::build(&two).unwrap_err(),
        PartsError::SharedOwner {
            first: "track.filter",
            second: "track.amp"
        }
    );
}

#[test]
fn two_parts_of_one_id_are_refused() {
    let two = [
        Part::new("track.amp", DIGITAL, FILTER, true),
        Part::new("track.amp", DIGITAL, AMP, true),
    ];
    assert_eq!(
        Parts::build(&two).unwrap_err(),
        PartsError::DuplicateId("track.amp")
    );
}

#[test]
fn a_part_of_no_owner_and_too_many_parts_are_refused() {
    let none = [Part::new("track.amp", DIGITAL, &[], true)];
    assert_eq!(
        Parts::build(&none).unwrap_err(),
        PartsError::Empty("track.amp")
    );
    let many = [Part::new("track.amp", DIGITAL, AMP, true); MAX_PARTS + 1];
    assert_eq!(Parts::build(&many).unwrap_err(), PartsError::TooMany);
}
