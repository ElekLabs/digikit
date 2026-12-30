use super::*;
use crate::mappings::{CC, NOTE};

#[test]
fn a_control_is_caught_once_while_armed() {
    let word = ControlWord::new();
    assert!(!word.catch([0xb0, 20, 1]), "not armed");
    word.arm(false);
    assert_eq!(word.take(), None);
    assert!(word.catch([0xb5, 20, 1]));
    assert!(!word.catch([0xb0, 21, 1]), "the next one sets knobs again");
    assert_eq!(word.take(), Some((CC << 4 | 5, 20)));
    assert_eq!(word.take(), None);
}

#[test]
fn disarm_drops_what_was_caught() {
    let word = ControlWord::new();
    word.arm(false);
    assert!(word.catch([0xb0, 20, 1]));
    word.disarm();
    assert_eq!(word.take(), None);
    assert!(!word.catch([0xb0, 20, 1]));
}

#[test]
fn numbers_that_are_no_knob_are_not_caught() {
    let word = ControlWord::new();
    word.arm(false);
    for number in [6, 38, 96, 97, 98, 99, 100, 101, 120, 123, 127] {
        assert!(!word.catch([0xb0, number, 0]), "{number}");
    }
    for number in [0, 5, 7, 37, 39, 95, 102, 119] {
        word.arm(false);
        assert!(word.catch([0xb0, number, 0]), "{number}");
    }
}

#[test]
fn a_whole_nrpn_message_is_not_caught_and_the_next_knob_is() {
    let word = ControlWord::new();
    word.arm(false);
    // parameter number, value, and a step up and down: none of it is taken from the firmware
    for number in [99, 98, 6, 38, 96, 97] {
        assert!(!word.catch([0xb0, number, 1]), "{number}");
    }
    assert!(word.catch([0xb0, 20, 1]));
    assert_eq!(word.take(), Some((CC << 4, 20)));
}

#[test]
fn a_note_is_caught_only_for_an_action() {
    let word = ControlWord::new();
    word.arm(false);
    assert!(!word.catch([0x90, 60, 100]));
    word.arm(true);
    assert!(!word.catch([0x90, 60, 0]), "a release");
    assert!(word.catch([0x93, 60, 100]));
    assert_eq!(word.take(), Some((NOTE << 4 | 3, 60)));
}
