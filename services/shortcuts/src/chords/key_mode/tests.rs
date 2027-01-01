use super::*;
use dkrt_sdk::{E_BUSY, E_CONTEXT, E_RANGE};

const YES: u32 = 11;
const NO: u32 = 12;
const OTHER: u32 = 13;

unsafe extern "C" fn on(_: *mut u8, _: u32) {}
unsafe extern "C" fn off(_: *mut u8, _: u32) {}

fn key(key: u32) -> ModeKey {
    ModeKey {
        key,
        on: Some(on),
        off: Some(off),
    }
}

fn mode() -> KeyMode {
    let mut m = KeyMode::new();
    m.begin(2, 7, core::ptr::null_mut(), &[key(YES), key(NO)])
        .unwrap();
    m
}

/// The place in the table of a taken press, or `None` when the mode leaves the key.
fn taken(press: ModePress) -> Option<u32> {
    match press {
        ModePress::Other => None,
        ModePress::Taken(call) => Some(call.expect("an on").index),
    }
}

#[test]
fn a_press_is_taken_only_for_a_key_of_the_mode_over_the_main_page() {
    // the mode on, the key, the main page on top, what the mode takes
    let cases = [
        (true, YES, true, Some(0)),
        (true, NO, true, Some(1)),
        (true, OTHER, true, None),
        // a menu, a popup, a question or a module's page is on top
        (true, YES, false, None),
        (false, YES, true, None),
        (true, 0, true, None),
    ];
    for (on, key, main_page, expect) in cases {
        let mut m = if on { mode() } else { KeyMode::new() };
        assert_eq!(
            taken(m.press(key, main_page)),
            expect,
            "{on} {key} {main_page}"
        );
        // only a taken key has a release
        assert_eq!(m.release(key).map(|c| c.index), expect);
        assert!(m.release(key).is_none(), "once");
    }
}

#[test]
fn a_second_module_is_refused_and_only_the_owner_ends_the_mode() {
    let mut m = mode();
    let none = core::ptr::null_mut();
    assert_eq!(m.begin(3, 1, none, &[key(OTHER)]), Err(E_BUSY));
    assert!(m.has(YES) && !m.has(OTHER));
    m.end(3);
    m.end(0);
    assert_eq!(m.owner(), 2);
    m.end(2);
    m.end(2);
    assert!(m.owner() == 0 && !m.has(YES));
    assert_eq!(m.begin(3, 1, none, &[key(OTHER)]), Ok(()));
}

#[test]
fn a_table_that_is_not_one_is_refused_and_changes_nothing() {
    let none = core::ptr::null_mut();
    let mut m = mode();
    let many: std::vec::Vec<ModeKey> = (1..=MODE_KEYS as u32 + 1).map(key).collect();
    for bad in [&[][..], &[key(0)], &[key(YES), key(YES)], &many] {
        assert_eq!(m.begin(2, 7, none, bad), Err(E_RANGE));
        assert!(m.has(YES) && m.has(NO));
    }
    assert_eq!(m.begin(0, 7, none, &[key(YES)]), Err(E_CONTEXT));
}

#[test]
fn a_key_taken_before_the_mode_ends_has_no_call_left() {
    let mut m = mode();
    assert_eq!(taken(m.press(NO, true)), Some(1));
    m.end(2);
    assert!(m.release(NO).is_none());
}
