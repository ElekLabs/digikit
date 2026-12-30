//! The event bytes the content callback reads: the words of `dk_input_event`, big endian, in the layout the C header declares.
use super::*;
use std::vec::Vec;

const HEADER: &str = include_str!("../../../../../sdk/include/dk/platform/input_event.h");

/// The members of `struct dk_input_event` in header order, as (name, type): read from the header, so a change there breaks the test.
fn header_layout() -> Vec<(&'static str, &'static str)> {
    let body = HEADER
        .split("struct dk_input_event {")
        .nth(1)
        .and_then(|s| s.split('}').next())
        .expect("struct dk_input_event in the header");
    body.lines()
        .filter_map(|l| {
            let decl = l.split("/*").next()?.trim().strip_suffix(';')?;
            let (ty, name) = decl.rsplit_once(' ')?;
            Some((name.trim(), ty.trim()))
        })
        .collect()
}

#[test]
fn an_encoder_turn_is_the_big_endian_words_of_the_header_struct() {
    let fields = header_layout();
    // every member is one 32-bit word, so the offset of a member is four times its place; the size is the count
    assert!(fields
        .iter()
        .all(|(_, t)| *t == "uint32_t" || *t == "int32_t"));
    assert_eq!(
        fields.len() * 4,
        INPUT_EVENT_BYTES,
        "size of dk_input_event"
    );
    let names: Vec<&str> = fields.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        names,
        ["kind", "control", "flags", "delta", "coarse"],
        "the members and their order"
    );
    let words: Vec<u32> = InputEvent::encoder(9, -2, true, false)
        .to_bytes()
        .chunks(4)
        .map(|w| u32::from_be_bytes(w.try_into().unwrap()))
        .collect();
    let at = |name: &str| words[names.iter().position(|n| *n == name).unwrap()];
    assert_eq!(
        [
            at("kind"),
            at("control"),
            at("flags"),
            at("delta"),
            at("coarse")
        ],
        [dkrt_sdk::input::INPUT_ENCODER, 9, 0, (-2i32) as u32, 1]
    );
}
