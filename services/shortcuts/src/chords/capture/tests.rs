use super::*;
use crate::key_range::KeyRange;
use dkrt_abi::profiles::ALL;
use dkrt_sdk::keys::{NO, TRIG1, TRK, YES};

fn target(group: bool) -> CaptureTarget {
    CaptureTarget {
        owner: 1,
        generation: 1,
        target: dkrt_abi::binding::TargetId::new(1, 7),
        group,
    }
}

fn page() -> TopPage {
    TopPage::new(
        dkrt_sdk::module_owner::ModuleOwner::from_id(1).unwrap(),
        5,
        0,
        0,
        false,
    )
}

fn none(_: u32) -> Option<KeyRange> {
    None
}

fn started(group: bool) -> Capture {
    let mut c = Capture::new();
    c.start(target(group), &page());
    c
}

#[test]
fn the_first_key_is_held_and_the_next_completes_the_chord() {
    let mut c = started(false);
    c.press(TRK, none);
    assert!(c.is_waiting());
    c.press(YES, none);
    assert_eq!(c.phase(), CapturePhase::Captured);
    let keys = c.keys().unwrap();
    assert_eq!(
        (u32::from(keys.hold()), u32::from(keys.press().first())),
        (TRK, YES)
    );
}

#[test]
fn the_hold_key_again_changes_nothing_and_no_cancels() {
    let mut c = started(false);
    c.press(TRK, none);
    c.press(TRK, none);
    assert!(c.is_waiting());
    c.press(NO, none);
    assert_eq!(c.phase(), CapturePhase::Cancelled);
    assert!(c.keys().is_none());
}

#[test]
fn the_press_of_a_group_target_is_the_device_group_that_has_the_key() {
    let panel = ALL[0];
    let group_of = |k: u32| {
        panel
            .key_groups
            .iter()
            .filter(|g| g.count != 0)
            .find(|g| k >= u32::from(g.first) && k - u32::from(g.first) < u32::from(g.count))
            .map(|g| KeyRange::new(g.first, g.count))
    };
    let mut c = started(true);
    c.press(TRK, group_of);
    // a key that is in no group is no press of a group chord: the capture waits for one
    c.press(YES, group_of);
    assert!(c.is_waiting());
    c.press(TRIG1 + 2, group_of);
    let want = group_of(TRIG1 + 2).unwrap();
    let keys = c.keys().unwrap();
    assert_eq!(
        (keys.press().first(), keys.press().count()),
        (want.first(), want.count())
    );
}

#[test]
fn a_capture_ends_unless_its_page_is_on_top() {
    let mut c = started(false);
    c.keep_on(Some(&page()));
    assert!(c.is_waiting());
    // the focused control's chords and the modal flag are no part of the page
    c.keep_on(Some(&TopPage::new(
        dkrt_sdk::module_owner::ModuleOwner::from_id(1).unwrap(),
        5,
        0x40,
        2,
        true,
    )));
    assert!(c.is_waiting());
    c.keep_on(None);
    assert_eq!(c.phase(), CapturePhase::Idle);
    let mut c = started(false);
    c.keep_on(Some(&TopPage::new(
        dkrt_sdk::module_owner::ModuleOwner::from_id(1).unwrap(),
        6,
        0,
        0,
        false,
    )));
    assert_eq!(c.phase(), CapturePhase::Idle);
}
