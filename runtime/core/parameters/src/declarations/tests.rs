use super::fake::{Module, Tables, EFFECT, MACHINE, SETTING};
use super::*;
use dkrt_abi::declared::DeclaredParameter;
use dkrt_abi::parameter::{PARAMETER_CHOICE, SCOPE_MODULE};
use dkrt_sdk::E_CONTRACT;

/// One module with the units mixed in its table, and another behind a record without a table.
const TABLES: Tables = Tables(&[
    Module {
        owner: 2,
        id: 7,
        entries: &[
            (MACHINE, 1, 10),
            (SETTING, u32::MAX, 11),
            (MACHINE, 0, 12),
            (MACHINE, 1, 13),
            (EFFECT, 0, 14),
            (MACHINE, 0, 15),
            // a setting that names its word
            (SETTING, 1, 16),
        ],
    },
    Module {
        owner: 5,
        id: 8,
        entries: &[(EFFECT, 0, 10)],
    },
]);

fn place(module: u32, item: u32) -> Result<(u8, u16, u16, u16), Status> {
    let mut info = ParameterInfo::EMPTY;
    match locate(&TABLES, TargetId::new(module, item), &mut info)? {
        Found::Place(at) => Ok((at.owner, at.unit, at.in_unit, at.in_kind)),
        Found::Word(_) => Err(E_CONTRACT),
    }
}

#[test]
fn a_parameter_stands_by_unit_and_then_by_table_order() {
    assert_eq!(place(7, 12), Ok((2, 0, 0, 0)));
    assert_eq!(place(7, 15), Ok((2, 0, 1, 1)));
    assert_eq!(place(7, 10), Ok((2, 1, 0, 2)));
    assert_eq!(place(7, 13), Ok((2, 1, 1, 3)));
    // the kinds are counted apart, and each module by itself
    assert_eq!(place(7, 14), Ok((2, 0, 0, 0)));
    assert_eq!(place(8, 10), Ok((5, 0, 0, 0)));
}

#[test]
fn a_setting_with_no_word_and_an_id_of_no_module_are_not_found() {
    assert_eq!(place(7, 11), Err(E_NOT_FOUND));
    assert_eq!(place(7, 99), Err(E_NOT_FOUND));
    assert_eq!(place(9, 10), Err(E_NOT_FOUND));
}

#[test]
fn an_effect_knob_is_one_of_the_kit() {
    let mut info = ParameterInfo::EMPTY;
    let _ = locate(&TABLES, TargetId::new(8, 10), &mut info);
    assert_eq!((info.scope, info.range.max), (SCOPE_KIT, 0x7f00));
}

#[test]
fn a_setting_with_a_word_is_a_parameter_of_its_module_on_no_track() {
    let mut info = ParameterInfo::EMPTY;
    let at = locate(&TABLES, TargetId::new(7, 16), &mut info);
    assert_eq!(at, Ok(Found::Word(1)));
    assert_eq!((info.scope, info.range.max), (SCOPE_MODULE, 0x7f00));
}

/// A module with one parameter, as the test gives it.
struct One(DeclaredParameter);

impl Declarations for One {
    fn parameter(&self, _: u8, index: u32, out: &mut DeclaredParameter) -> bool {
        *out = self.0;
        index == 0
    }

    fn module(&self, _: u8) -> u32 {
        7
    }

    fn glyph_kind(&self, _: u32) -> u8 {
        0
    }

    fn word(&self, _: u32) -> i32 {
        0
    }

    fn set_word(&self, _: u32, _: i32) {}
}

/// The knobs that MORPH must switch and not move: a sample slot and a play mode by their row templates (`DK_ROW_SLOT`, `DK_ROW_PLAY`), a list by its offered
/// options. An effect's knob holds `dsp_min` where a machine's holds the options.
#[test]
fn the_directory_says_which_knob_is_a_choice() {
    for (unit_kind, feel, offered, choice) in [
        (MACHINE, 6, 0, PARAMETER_CHOICE),
        (MACHINE, 5, 0x8741, PARAMETER_CHOICE),
        (MACHINE, 0, 0x8741, PARAMETER_CHOICE),
        (MACHINE, 0, 0, 0),
        (EFFECT, 0, 0x8741, 0),
    ] {
        let one = One(DeclaredParameter {
            id: 10,
            unit_kind,
            unit: 0,
            feel,
            dsp: [offered, 0, 0],
            ..DeclaredParameter::EMPTY
        });
        let mut info = ParameterInfo::EMPTY;
        let _ = locate(&one, TargetId::new(7, 10), &mut info);
        assert_eq!(
            info.flags & PARAMETER_CHOICE,
            choice,
            "row {feel}, options {offered:#x}"
        );
    }
}
