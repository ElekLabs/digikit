use super::input_result;

/// `DKM_INPUT_*` of the header is written once, in C; the Rust answers must be the same numbers.
#[test]
fn the_input_answers_are_the_ones_of_the_header() {
    let header = include_str!("../../../../apps/digikit-menu/src/dkm_browser.h");
    for (name, value) in [
        ("DKM_INPUT_UNHANDLED", input_result::UNHANDLED),
        ("DKM_INPUT_CONSUMED", input_result::CONSUMED),
        ("DKM_INPUT_MOVED", input_result::MOVED),
        ("DKM_INPUT_PICKED", input_result::PICKED),
        ("DKM_INPUT_BACK", input_result::BACK),
        ("DKM_INPUT_CHANGED", input_result::CHANGED),
    ] {
        let rest = header
            .split(name)
            .nth(1)
            .unwrap_or_else(|| panic!("{name} is not in dkm_browser.h"));
        let number: u32 = rest
            .trim_start_matches([' ', '='])
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(number, value, "{name}");
    }
}

/// The key and encoder mapping is dkcontrols': a level-encoder click is a key the list picks with, and an encoder A-H turn is not the level encoder's.
#[test]
fn the_input_mapping_is_the_shared_one() {
    use dkrt_sdk::{input, keys};
    assert!(dkcontrols::control_event(input::INPUT_KEY, keys::LEVEL_PUSH, 0, 0, false).is_some());
    assert!(dkcontrols::control_event(
        input::INPUT_ENCODER,
        input::INPUT_ENCODER_LEVEL,
        0,
        1,
        false
    )
    .is_some());
    assert!(dkcontrols::control_event(99, 0, 0, 0, false).is_none());
}
