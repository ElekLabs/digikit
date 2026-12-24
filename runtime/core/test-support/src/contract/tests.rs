use super::fixture::{excuses_equal_loads, resolve_word};
use super::OWNER_PTR_TAG;

const ALL: &[(&str, &str)] = &[
    ("memory", "a"),
    ("dsp", "b"),
    ("settings", "c"),
    ("state", "d"),
];

#[test]
fn only_a_service_that_declares_itself_stateless_skips_the_differ_assertion() {
    assert!(excuses_equal_loads(true, ALL));
    // a service that lists every area keeps the full assertion
    assert!(!excuses_equal_loads(false, ALL));
    // a stateless service that leaves an area out is not excused either
    assert!(!excuses_equal_loads(true, &ALL[..3]));
}

#[test]
fn a_word_is_owner_relative_exactly_when_it_lies_in_the_owner() {
    let one = 0x4000_0000..0x4000_0100;
    let two = 0x4000_0400..0x4000_0500;
    // a pointer into the owner compares by its offset, whichever owner it is
    assert_eq!(resolve_word(Some(&one), 0x4000_0010), OWNER_PTR_TAG | 0x10);
    assert_eq!(resolve_word(Some(&two), 0x4000_0410), OWNER_PTR_TAG | 0x10);
    // a value that is no address of the owner stays a value, also when its low bits look like one
    assert_eq!(resolve_word(Some(&one), 0x0000_0010), 0x10);
    assert_eq!(resolve_word(Some(&one), 0x4000_0100), 0x4000_0100);
    assert_eq!(resolve_word(Some(&one), 0xc0de_0010), 0xc0de_0010);
    assert_eq!(resolve_word(None, 0x4000_0010), 0x4000_0010);
}

#[test]
#[should_panic(expected = "without the lock of the service statics")]
fn a_start_without_the_lock_is_refused() {
    super::assert_locked("a start");
}

#[test]
fn a_start_under_the_lock_is_accepted_and_the_lock_ends_with_the_guard() {
    {
        let _g = super::locked();
        super::assert_locked("a start");
    }
    assert!(std::panic::catch_unwind(|| super::assert_locked("a start")).is_err());
}
