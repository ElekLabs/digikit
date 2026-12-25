use super::*;

#[test]
fn whole_admits_up_to_the_area() {
    let room = Room::whole();
    assert!(room.admits(100, AREA));
    assert!(!room.admits(100, AREA + 1));
}

#[test]
fn a_reserve_stops_growth_short_of_the_area() {
    let room = Room::keeping(1000);
    assert!(room.admits(100, AREA - 1000));
    assert!(!room.admits(100, AREA - 999));
}

#[test]
fn a_write_that_does_not_grow_is_always_admitted() {
    let room = Room::keeping(4000);
    // an image saved before the part existed: 300 bytes into the reserve
    let used = AREA - 4000 + 300;
    assert!(room.admits(used, used));
    assert!(room.admits(used, used - 1));
    assert!(!room.admits(used, used + 1));
}

#[test]
fn a_reserve_past_the_area_leaves_no_growth() {
    let room = Room::keeping(AREA * 2);
    assert!(!room.admits(100, 101));
    assert!(room.admits(100, 100));
}

#[test]
fn free_is_what_is_left_whatever_the_reserve() {
    assert_eq!(Room::free(1000), AREA - 1000);
    assert_eq!(Room::free(AREA + 5), 0);
}
