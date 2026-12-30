use super::*;
use crate::mappings::CC;
use crate::mappings::{MODULE, STOCK};
use dkrt_sdk::{E_TABLE_FULL, E_UNMAPPABLE};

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
    assert!(learn.start(100));
    learn
}

fn selected(code: u16) -> Learn {
    let mut learn = on();
    learn.select(Ok(knob(code)), 100);
    learn
}

#[test]
fn off_it_takes_no_knob_and_no_control() {
    let mut learn = Learn::new();
    learn.select(Ok(knob(5)), 1);
    assert!(!learn.take(CC << 4, 1, 1));
    assert!(!learn.tick(1));
    assert_eq!(learn.stage(), Stage::Off);
}

#[test]
fn a_knob_and_a_control_make_a_mapping_and_it_waits_for_the_next_knob() {
    let mut learn = selected(36);
    assert_eq!(learn.stage(), Stage::Control);
    assert!(learn.take(CC << 4 | 3, 20, 200));
    let mapping = learn.state().mapping;
    assert_eq!(
        (mapping.source, mapping.number, mapping.code, mapping.to),
        (CC << 4 | 3, 20, 36, 127)
    );
    learn.saved(Ok(7));
    assert_eq!(learn.stage(), Stage::Knob);
    assert_eq!((learn.state().reason, learn.state().slot), (0, 7));
}

#[test]
fn the_same_knob_selects_again_and_another_changes_the_selection() {
    let mut learn = selected(36);
    let serial = learn.state().serial;
    learn.select(Ok(knob(36)), 101);
    assert_eq!(
        (learn.stage(), learn.state().mapping.code),
        (Stage::Control, 36)
    );
    assert_ne!(learn.state().serial, serial);
    let mut module = knob(0);
    module.target = MODULE << 5;
    learn.select(Ok(module), 102);
    assert_eq!(learn.state().mapping.target_kind(), MODULE);
}

#[test]
fn a_refused_knob_tells_why_and_selects_nothing() {
    let mut learn = selected(36);
    learn.select(Err(E_UNMAPPABLE), 101);
    assert_eq!(learn.stage(), Stage::Knob);
    assert_eq!(learn.state().reason, E_UNMAPPABLE);
    assert!(!learn.take(CC << 4, 1, 102));
}

#[test]
fn a_refused_save_is_told_and_learn_goes_on() {
    let mut learn = selected(36);
    assert!(learn.take(CC << 4, 1, 101));
    learn.saved(Err(E_TABLE_FULL));
    assert_eq!(learn.stage(), Stage::Knob);
    assert_eq!(
        (learn.state().reason, learn.state().slot),
        (E_TABLE_FULL, NO_SLOT)
    );
}

#[test]
fn it_ends_after_thirty_seconds_without_a_knob_or_a_control() {
    let mut learn = on();
    learn.tick(100 + TIMEOUT - 1);
    assert_eq!(learn.stage(), Stage::Knob);
    learn.select(Ok(knob(1)), 100 + TIMEOUT - 1);
    learn.tick(100 + TIMEOUT);
    assert_eq!(
        learn.stage(),
        Stage::Control,
        "the knob began the time again"
    );
    learn.take(CC << 4, 1, 100 + TIMEOUT);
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
    assert!(!learn.start(500));
    assert_eq!(
        learn.stage(),
        Stage::Control,
        "a second start keeps the knob"
    );
    learn.stop();
    let serial = learn.state().serial;
    learn.stop();
    assert_eq!(learn.state().serial, serial);
    learn.start(600);
    assert_eq!(learn.state().mapping, Mapping::NONE);
}
