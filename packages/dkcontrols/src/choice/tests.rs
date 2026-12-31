use super::{is_choice, narrow_number};
use dkrt_sdk::rows::{ROW_ENCODER, ROW_FADER, ROW_ONOFF, ROW_PAN, ROW_PLAY, ROW_SLOT, ROW_TUNE};

#[test]
fn a_list_and_a_picker_are_choices_and_a_number_is_none() {
    let cases = [
        ("a plain knob", ROW_ENCODER, 0, false, false),
        ("a fader", ROW_FADER, 0, false, false),
        ("a pan knob", ROW_PAN, 0, false, false),
        ("a tune knob", ROW_TUNE, 0, false, false),
        ("an on/off switch", ROW_ONOFF, 0, false, true),
        ("a play mode", ROW_PLAY, 0, false, true),
        ("a sample slot", ROW_SLOT, 0, false, true),
        (
            "a knob with offered options",
            ROW_ENCODER,
            0x21,
            false,
            true,
        ),
        (
            "a knob with a picture for each state",
            ROW_ENCODER,
            0,
            true,
            true,
        ),
    ];
    for (what, role, offered, states, choice) in cases {
        assert_eq!(is_choice(role, offered, states), choice, "{what}");
    }
}

#[test]
fn a_number_with_few_values_can_be_modes() {
    assert_eq!(narrow_number(0, 3 << 8, ROW_ENCODER, 0, false), Some(4));
    assert_eq!(narrow_number(0, 15 << 8, ROW_ENCODER, 0, false), Some(16));
    assert_eq!(narrow_number(0, 16 << 8, ROW_ENCODER, 0, false), None);
    assert_eq!(narrow_number(0, 1 << 8, ROW_ONOFF, 0, false), None);
    assert_eq!(narrow_number(0, 3 << 8, ROW_ENCODER, 0x0f, false), None);
}
