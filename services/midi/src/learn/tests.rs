use super::*;
use crate::mappings::{MODULE, STOCK};
use dkrt_sdk::{E_TABLE_FULL, E_UNMAPPABLE};

const IDS: KeyIds = KeyIds {
    first_push: 41,
    no: 12,
};
const DOWN: u32 = INPUT_FLAG_DOWN;
const UP_TAP: u32 = INPUT_FLAG_TAP;
const REPEAT: u32 = INPUT_FLAG_DOWN | INPUT_FLAG_REPEAT;

fn knob(code: u16) -> Mapping {
    Mapping {
        target: STOCK << 5,
        code,
        to: 127,
        ..Mapping::NONE
    }
}

fn on() -> Learn {
    let mut learn = Learn::new();
    learn.start(100);
    learn
}

fn selected(code: u16) -> Learn {
    let mut learn = on();
    learn.press(Ok(knob(code)), 100);
    learn
}

#[test]
fn off_it_takes_no_key_and_no_press_or_control() {
    let mut learn = Learn::new();
    assert_eq!(learn.key(IDS, 41, DOWN), Key::Pass);
    learn.press(Ok(knob(5)), 1);
    learn.control(0, 1, 1, |_| panic!("no save"));
    assert!(!learn.tick(1));
    assert_eq!(learn.stage(), Stage::Off);
}

#[test]
fn a_new_press_of_a_data_knob_is_taken_and_its_repeats_and_release_are_left_to_the_capture() {
    let mut learn = on();
    assert_eq!(learn.key(IDS, 41, DOWN), Key::Knob(0));
    assert_eq!(learn.key(IDS, 41, REPEAT), Key::Pass);
    assert_eq!(learn.key(IDS, 41, UP_TAP), Key::Pass);
    assert_eq!(learn.key(IDS, 48, DOWN), Key::Knob(7));
    for other in [40, 49, 12, 17] {
        assert_eq!(learn.key(IDS, other, DOWN), Key::Pass, "{other}");
    }
}

#[test]
fn press_then_control_saves_and_waits_for_the_next_knob() {
    let mut learn = selected(36);
    assert_eq!(learn.stage(), Stage::Control);
    let mut saved = None;
    learn.control(3, 20, 200, |m| {
        saved = Some(*m);
        Ok(7)
    });
    let saved = saved.expect("saved");
    assert_eq!(
        (saved.source, saved.number, saved.code, saved.to),
        (CC << 4 | 3, 20, 36, 127)
    );
    assert_eq!(learn.stage(), Stage::Knob);
    assert_eq!((learn.outcome().reason, learn.outcome().slot), (0, 7));
    assert_eq!(learn.mapping(), &saved);
}

#[test]
fn the_same_press_again_selects_again_and_another_knob_changes_the_selection() {
    let mut learn = selected(36);
    let serial = learn.outcome().serial;
    learn.press(Ok(knob(36)), 101);
    assert_eq!((learn.stage(), learn.mapping().code), (Stage::Control, 36));
    assert_ne!(learn.outcome().serial, serial);
    let mut module = knob(0);
    module.target = MODULE << 5;
    learn.press(Ok(module), 102);
    assert_eq!(learn.mapping().target_kind(), MODULE);
}

#[test]
fn a_refused_press_tells_why_and_selects_nothing() {
    let mut learn = selected(36);
    learn.press(Err(E_UNMAPPABLE), 101);
    assert_eq!(learn.stage(), Stage::Knob);
    assert_eq!(learn.outcome().reason, E_UNMAPPABLE);
    learn.control(0, 1, 102, |_| panic!("no save"));
}

#[test]
fn a_failed_save_is_told_and_learn_goes_on() {
    let mut learn = selected(36);
    learn.control(0, 1, 101, |_| Err(E_TABLE_FULL));
    assert_eq!(learn.stage(), Stage::Knob);
    assert_eq!(
        (learn.outcome().reason, learn.outcome().slot),
        (E_TABLE_FULL, NO_SLOT)
    );
}

#[test]
fn a_tap_of_no_ends_it_at_the_release() {
    let mut learn = on();
    assert_eq!(learn.key(IDS, 12, DOWN), Key::Pass);
    assert_eq!(learn.stage(), Stage::Knob, "not at the press");
    assert_eq!(learn.key(IDS, 12, UP_TAP), Key::Ended);
    assert_eq!(learn.stage(), Stage::Off);
}

#[test]
fn a_held_no_does_not_end_it() {
    let mut learn = on();
    learn.key(IDS, 12, DOWN);
    learn.key(IDS, 12, REPEAT);
    learn.key(IDS, 12, REPEAT | INPUT_FLAG_HOLD);
    assert_eq!(learn.key(IDS, 12, UP_TAP), Key::Pass);
    assert_eq!(learn.stage(), Stage::Knob);
}

#[test]
fn no_with_another_key_does_not_end_it() {
    // another key after NO: the firmware gives the release no tap flag, and LEARN sees the press too
    let mut learn = on();
    learn.key(IDS, 12, DOWN);
    learn.key(IDS, 26, DOWN);
    learn.key(IDS, 26, UP_TAP);
    assert_eq!(learn.key(IDS, 12, UP_TAP), Key::Pass);
    // NO after another key that is still held, also one held before LEARN began
    let mut learn = Learn::new();
    learn.key(IDS, 16, DOWN);
    learn.start(1);
    learn.key(IDS, 12, DOWN);
    assert_eq!(learn.key(IDS, 12, UP_TAP), Key::Pass);
    // with FUNC
    learn.key(IDS, 16, UP_TAP);
    learn.key(IDS, 12, DOWN | INPUT_FLAG_FUNC);
    assert_eq!(learn.key(IDS, 12, UP_TAP | INPUT_FLAG_FUNC), Key::Pass);
    assert_eq!(learn.stage(), Stage::Knob);
    // and alone again
    learn.key(IDS, 12, DOWN);
    assert_eq!(learn.key(IDS, 12, UP_TAP), Key::Ended);
}

#[test]
fn a_release_of_no_that_began_before_learn_does_not_end_it() {
    let mut learn = Learn::new();
    learn.key(IDS, 12, DOWN);
    learn.start(1);
    assert_eq!(learn.key(IDS, 12, UP_TAP), Key::Pass);
    assert_eq!(learn.stage(), Stage::Knob);
}

#[test]
fn it_ends_after_thirty_seconds_without_a_press_or_a_control() {
    let mut learn = on();
    learn.tick(100 + TIMEOUT - 1);
    assert_eq!(learn.stage(), Stage::Knob);
    learn.press(Ok(knob(1)), 100 + TIMEOUT - 1);
    learn.tick(100 + TIMEOUT);
    assert_eq!(
        learn.stage(),
        Stage::Control,
        "the press began the time again"
    );
    learn.control(0, 1, 100 + TIMEOUT, |_| Ok(0));
    learn.tick(100 + 2 * TIMEOUT - 1);
    assert_eq!(learn.stage(), Stage::Knob);
    learn.tick(100 + 2 * TIMEOUT);
    assert_eq!(learn.stage(), Stage::Off);
}

#[test]
fn the_light_is_pulsed_while_it_is_on() {
    let mut learn = on();
    assert!(learn.tick(100));
    assert!(!learn.tick(101));
    assert!(!learn.tick(100 + BLINK_PERIOD - 1));
    assert!(learn.tick(100 + BLINK_PERIOD));
    learn.stop();
    assert!(!learn.tick(100 + 2 * BLINK_PERIOD));
}

#[test]
fn start_and_stop_are_safe_to_repeat() {
    let mut learn = selected(36);
    learn.start(500);
    assert_eq!(
        learn.stage(),
        Stage::Control,
        "a second start keeps the knob"
    );
    learn.stop();
    let serial = learn.outcome().serial;
    learn.stop();
    assert_eq!(learn.outcome().serial, serial);
    learn.start(600);
    assert_eq!(learn.mapping(), &Mapping::NONE);
}
