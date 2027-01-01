use super::super::{Kind, OwnerRange, PickedBy};
use super::*;

const DIGITAL: &[Kind] = &[Kind::Digital];
const FILTER: &[OwnerRange] = &[
    OwnerRange::new(7, 6, PickedBy::Filter),
    OwnerRange::new(15, 1, PickedBy::Always),
];
const AMP: &[OwnerRange] = &[OwnerRange::new(13, 1, PickedBy::Always)];

#[test]
fn an_owner_belongs_to_one_part_or_to_none() {
    let parts = Parts::build(&[
        Part::new("track.filter", DIGITAL, FILTER),
        Part::new("track.amp", DIGITAL, AMP),
    ])
    .unwrap();
    let of = |owner| parts.part_of(owner).map(Part::id);
    assert_eq!(
        [6, 7, 12, 13, 14, 15].map(of),
        [
            None,
            Some("track.filter"),
            Some("track.filter"),
            Some("track.amp"),
            None,
            Some("track.filter")
        ]
    );
}

#[test]
fn parts_that_share_an_owner_are_refused() {
    let wide = [OwnerRange::new(12, 2, PickedBy::Always)];
    let two = [
        Part::new("track.filter", DIGITAL, FILTER),
        Part::new("track.amp", DIGITAL, &wide),
    ];
    assert_eq!(
        Parts::build(&two).unwrap_err(),
        PartsError::SharedOwner {
            first: "track.filter",
            second: "track.amp"
        }
    );
}
