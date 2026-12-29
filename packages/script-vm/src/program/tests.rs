use super::Program;
use crate::error::Error;
use crate::isa::*;
use crate::test_file::{file, signed, word};

fn verdict(bytes: &[u8]) -> Option<Error> {
    Program::parse(bytes).err()
}

fn one_function(code: &[u32]) -> Option<Error> {
    verdict(&file(&[(1, 4, code)]))
}

#[test]
fn a_function_that_returns_is_accepted() {
    assert_eq!(one_function(&[word(RETV, 0, 0, 0)]), None);
}

#[test]
fn the_header_must_be_ours() {
    let good = file(&[(1, 4, &[word(RETV, 0, 0, 0)])]);
    for (at, value) in [(0, b'X'), (2, VERSION + 1), (3, 1)] {
        let mut bad = good.clone();
        bad[at] = value;
        assert_eq!(verdict(&bad), Some(Error::BadFile), "byte {at}");
    }
    assert_eq!(verdict(&good[..good.len() - 1]), Some(Error::BadFile));
    assert_eq!(verdict(&[]), Some(Error::BadFile));
}

#[test]
fn an_operand_outside_the_program_is_refused() {
    for code in [
        word(MOV, 4, 0, 0),
        word(ADD, 0, 0, 4),
        word(CALL, 0, 1, 0),
        word(PARAM, 0, 0, 0),
        word(LDK, 0, 0, 0),
        word(DIVI, 0, 0, 0),
        word(0xff, 0, 0, 0),
    ] {
        assert_eq!(
            one_function(&[code, word(RETV, 0, 0, 0)]),
            Some(Error::Verify),
            "{code:#x}"
        );
    }
}

#[test]
fn a_jump_cannot_leave_its_function_or_go_back() {
    let end = word(RETV, 0, 0, 0);
    assert_eq!(one_function(&[signed(JF, 0, 0), end]), None);
    for code in [signed(JF, 0, 1), signed(JT, 0, -1)] {
        assert_eq!(one_function(&[code, end]), Some(Error::Verify), "{code:#x}");
    }
    let back = word(JMP, 0xff, 0xff, 0xff);
    assert_eq!(one_function(&[back, end]), Some(Error::Verify));
    // only FORNEXT goes back, and never forward
    assert_eq!(one_function(&[signed(FORNEXT, 0, -1), end]), None);
    assert_eq!(
        one_function(&[signed(FORNEXT, 0, 0), end]),
        Some(Error::Verify)
    );
}

#[test]
fn a_function_must_end_itself() {
    assert_eq!(one_function(&[word(MOV, 0, 1, 0)]), Some(Error::Verify));
}

#[test]
fn the_entry_takes_one_argument() {
    let code = [word(RETV, 0, 0, 0)];
    assert_eq!(verdict(&file(&[(0, 4, &code)])), Some(Error::BadFile));
}
