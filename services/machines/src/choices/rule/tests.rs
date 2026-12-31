use super::is_choice;
use dkrt_sdk::rows::{ROW_ENCODER, ROW_FADER, ROW_ONOFF, ROW_PAN, ROW_PLAY, ROW_SLOT, ROW_TUNE};
use dkrt_svc_bitmap::glyph::{KIND_STATES, KIND_STATIC, KIND_VALUE};

#[test]
fn a_list_and_a_picker_are_choices_and_a_number_is_none() {
    const NONE: u8 = 0;
    let cases = [
        ("a plain knob", ROW_ENCODER, 0, NONE, false),
        (
            "a number with a picture of its value",
            ROW_ENCODER,
            0,
            KIND_VALUE,
            false,
        ),
        (
            "a number with a still picture",
            ROW_ENCODER,
            0,
            KIND_STATIC,
            false,
        ),
        ("a fader", ROW_FADER, 0, NONE, false),
        ("a pan knob", ROW_PAN, 0, NONE, false),
        ("a tune knob", ROW_TUNE, 0, NONE, false),
        ("an on/off switch", ROW_ONOFF, 0, NONE, true),
        ("a play mode", ROW_PLAY, 0, NONE, true),
        ("a sample slot", ROW_SLOT, 0, NONE, true),
        ("a knob with offered options", ROW_ENCODER, 0x21, NONE, true),
        (
            "a knob with a picture for each state",
            ROW_ENCODER,
            0,
            KIND_STATES,
            true,
        ),
    ];
    for (what, row, offered, glyph, choice) in cases {
        assert_eq!(is_choice(row, offered, glyph), choice, "{what}");
    }
}
