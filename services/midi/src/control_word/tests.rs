use super::*;
use crate::fake::control;
use crate::mappings::{CC, NOTE, NRPN};
use crate::source::Sources;

#[test]
fn a_control_is_caught_once_while_armed() {
    let word = ControlWord::new();
    assert!(!word.catch(&control([0xb0, 20, 1])), "not armed");
    word.arm(false);
    assert_eq!(word.take(), None);
    assert!(word.catch(&control([0xb5, 20, 1])));
    assert!(
        !word.catch(&control([0xb0, 21, 1])),
        "the next one sets knobs again"
    );
    assert_eq!(word.take(), Some((CC << 4 | 5, 20)));
    assert_eq!(word.take(), None);
}

#[test]
fn disarm_drops_what_was_caught() {
    let word = ControlWord::new();
    word.arm(false);
    assert!(word.catch(&control([0xb0, 20, 1])));
    word.disarm();
    assert_eq!(word.take(), None);
    assert!(!word.catch(&control([0xb0, 20, 1])));
}

#[test]
fn numbers_of_rpn_and_mode_messages_are_not_caught() {
    let word = ControlWord::new();
    for number in [100, 101, 120, 123, 127] {
        word.arm(false);
        assert!(!word.catch(&control([0xb0, number, 0])), "{number}");
    }
    for number in [0, 5, 7, 37, 39, 95, 102, 119] {
        word.arm(false);
        assert!(word.catch(&control([0xb0, number, 0])), "{number}");
    }
}

#[test]
fn an_nrpn_is_caught_at_its_data_with_the_whole_number() {
    let (word, sources) = (ControlWord::new(), Sources::new());
    word.arm(false);
    assert_eq!(sources.read([0xb0, 99, 1]), None);
    assert_eq!(sources.read([0xb0, 98, 20]), None);
    assert!(word.catch(&sources.read([0xb0, 6, 64]).expect("data")));
    assert_eq!(word.take(), Some((NRPN << 4, 1 << 7 | 20)));
}

#[test]
fn a_note_is_caught_only_for_an_action() {
    let word = ControlWord::new();
    word.arm(false);
    assert!(!word.catch(&control([0x90, 60, 100])));
    word.arm(true);
    assert!(!word.catch(&control([0x90, 60, 0])), "a release");
    assert!(word.catch(&control([0x93, 60, 100])));
    assert_eq!(word.take(), Some((NOTE << 4 | 3, 60)));
}
