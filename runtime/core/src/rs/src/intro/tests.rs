use super::*;

#[test]
fn check_orders_the_refusals() {
    assert_eq!(check(true, false, true, 1, true), OK);
    assert_eq!(check(true, false, true, TICKS_MAX, true), OK);
    assert_eq!(check(false, false, true, 10, true), E_NOT_FOUND);
    assert_eq!(check(true, false, false, 10, true), E_CONTRACT);
    assert_eq!(check(true, false, true, 0, true), E_CONTRACT);
    assert_eq!(check(true, false, true, TICKS_MAX + 1, true), E_CONTRACT);
    assert_eq!(check(true, true, true, 10, true), E_BUSY);
    assert_eq!(check(true, false, true, 10, false), E_BOOT_ONLY);
}

#[test]
fn only_the_owner_publishes_or_drops_a_request() {
    assert!(owns_request(REQUESTED, 3, 3));
    assert!(!owns_request(REQUESTED, 3, 4));
    assert!(!owns_request(0, 3, 3));
    assert!(!owns_request(COMMITTED, 3, 3));
    assert!(!owns_request(FINISHED, 3, 3));
}
