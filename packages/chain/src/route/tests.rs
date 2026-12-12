use super::*;

#[test]
fn wire_and_bit_round_trip_for_every_route() {
    for r in Route::ALL {
        assert_eq!(Route::from_wire(r.wire()), Some(r));
        assert_eq!(Route::from_bit(r.bit()), Some(r));
        assert_eq!(Route::from_name(r.name()), Some(r));
        assert!(r.in_mask(Route::ALL_BITS));
    }
}

#[test]
fn existing_numbers_are_kept() {
    assert_eq!((Route::Master.wire(), Route::Master.bit()), (0, 1));
    assert_eq!((Route::Send.wire(), Route::Send.bit()), (1, 2));
}

#[test]
fn unknown_numbers_are_refused() {
    assert_eq!(Route::from_wire(3), None);
    assert_eq!(Route::from_bit(0), None);
    assert_eq!(Route::from_bit(3), None, "two bits are not one route");
    assert_eq!(Route::from_bit(8), None);
}

#[test]
fn a_mask_collects_its_routes() {
    assert_eq!(Route::mask_of(&[Route::Master, Route::Send]), 3);
    assert_eq!(Route::mask_of(&[]), 0);
}
