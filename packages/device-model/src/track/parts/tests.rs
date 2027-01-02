use super::super::{Kind, OwnerRange, PickedBy};
use super::*;

const DIGITAL: &[Kind] = &[Kind::Digital];
const FILTER: &[OwnerRange] = &[
    OwnerRange::new(7, 6, PickedBy::Filter),
    OwnerRange::new(15, 1, PickedBy::Always),
];

#[test]
fn parts_that_share_an_owner_are_refused() {
    let wide = [OwnerRange::new(12, 2, PickedBy::Always)];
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
