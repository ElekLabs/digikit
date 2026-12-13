use super::*;

#[test]
fn a_pass_is_28_bits() {
    assert_eq!(PassNumber::of(0x1234_5678), 0x0234_5678);
    assert_eq!(PassNumber::of(1 << 28), 0, "the 2^28th pass is pass 0");
}

#[test]
fn passes_order_across_the_wrap_at_2_pow_28() {
    let last = (1 << 28) - 1;
    assert!(PassNumber::behind(last, 0), "pass 0 follows pass 2^28 - 1");
    assert!(PassNumber::behind(last - 1, 1));
    assert!(
        !PassNumber::behind(0, last),
        "2^28 - 1 is just before pass 0"
    );
    assert!(!PassNumber::behind(5, 5), "equal numbers are not behind");
    assert!(
        PassNumber::behind(last, 1 << 28),
        "a counter past 2^28 compares in 28 bits"
    );
    assert!(
        !PassNumber::behind(0, (1 << 27) + 1),
        "past half the range is before"
    );
}

#[test]
fn the_event_holds_the_track_and_the_pass() {
    assert_eq!(PassNumber::event(7, 2), 0x72);
    assert_eq!(PassNumber::event(0x0fff_ffff, 15), 0xffff_ffff);
    assert_eq!(PassNumber::event(1 << 28, 1), 1, "a pass is cut to 28 bits");
}
