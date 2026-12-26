use super::fixture::{stores, EFFECT, KNOBS};
use super::*;

#[test]
fn each_is_every_service_with_the_part() {
    assert_eq!(stores(&[]).each().count(), 0);
    assert_eq!(stores(&[KNOBS, EFFECT]).each().count(), 2);
}

#[test]
fn the_owner_of_a_parameter_is_the_service_that_finds_it() {
    let stores = stores(&[KNOBS, EFFECT]);
    let (store, row) = stores.owner_of(TargetId::new(9, 9)).ok().unwrap();
    assert_eq!(store.row_code(row, Track(16)), Ok(RowCode(200)));
    let missing = stores.owner_of(TargetId::new(9, 8)).map(|_| ());
    assert_eq!(missing, Err(E_NOT_FOUND));
}
