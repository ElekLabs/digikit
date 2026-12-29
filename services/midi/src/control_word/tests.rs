use super::*;

#[test]
fn a_control_is_caught_once_while_armed() {
    let word = ControlWord::new();
    assert!(!word.catch([0xb0, 20, 1]), "not armed");
    word.arm();
    assert_eq!(word.take(), None);
    assert!(word.catch([0xb5, 20, 1]));
    assert!(!word.catch([0xb0, 21, 1]), "the next one sets knobs again");
    assert_eq!(word.take(), Some((5, 20)));
    assert_eq!(word.take(), None);
}

#[test]
fn disarm_drops_what_was_caught() {
    let word = ControlWord::new();
    word.arm();
    assert!(word.catch([0xb0, 20, 1]));
    word.disarm();
    assert_eq!(word.take(), None);
    assert!(!word.catch([0xb0, 20, 1]));
}

#[test]
fn numbers_that_are_no_knob_are_not_caught() {
    let word = ControlWord::new();
    word.arm();
    for number in [98, 99, 100, 101, 120, 123, 127] {
        assert!(!word.catch([0xb0, number, 0]), "{number}");
    }
    for number in [0, 97, 102, 119] {
        word.arm();
        assert!(word.catch([0xb0, number, 0]), "{number}");
    }
}
