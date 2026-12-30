//! The state bytes and the layout header the C adapter asserts against `dk_page_state` and `dk_canvas`.
use super::*;
use crate::native_page::canvas_bytes::{
    CANVAS_BYTES, OFF_CANVAS_CALLS, OFF_CANVAS_HEIGHT, OFF_CANVAS_WIDTH,
};
use crate::native_page::fake_firmware::*;
use dkrt_test_support::FakeCore;

#[test]
fn state_reports_param_and_level_independently() {
    let core = FakeCore::new();
    let t = table(&core, 0, 1);
    let page = t.page(3, 1).unwrap();
    let v = FakeView::new()
        .set(40, 112 << 8)
        .set(10, 12345)
        .set(41, 5)
        .set(42, -6);
    let f = State::read(&v, page, 0);
    assert_eq!(
        (f.params()[7], f.level(), f.word_count()),
        (112 << 8, 12345, 2)
    );
    assert_eq!(*f.word_values(), [5, -6, 0, 0, 0, 0, 0, 0]);
    let v = FakeView::new().set(40, 122 << 8).set(10, 12345);
    let g = State::read(&v, page, 0);
    assert_eq!((g.params()[7], g.level()), (122 << 8, 12345));
    let v = FakeView::new().set(40, 122 << 8).set(10, 6789);
    assert_eq!(State::read(&v, page, 0).level, 6789);
}

#[test]
fn state_bytes_follow_the_offsets() {
    let core = FakeCore::new();
    let t = table(&core, 0, 1);
    let v = FakeView::new().set(40, 112 << 8).set(10, 6789).set(41, 5);
    let page = t.page(3, 1).unwrap();
    let bytes = State::read(&v, page, 5).to_bytes();
    let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(bytes.len(), STATE_BYTES);
    assert_eq!(
        (word(OFF_VERSION), word(OFF_SIZE), word(OFF_TRACK)),
        (1, 116, 5)
    );
    assert_eq!(word(OFF_PARAMS + 4 * 7), 112 << 8);
    assert_eq!((word(OFF_WORD_COUNT), word(OFF_WORD_VALUES)), (2, 5));
    assert_eq!(word(OFF_LEVEL), 6789);
    assert_eq!(
        OFF_WORD_STEPS + 32,
        STATE_BYTES,
        "the word steps are the last words"
    );
}

/// The header is what the C adapter asserts against the struct, so it must equal the Rust constants.
#[test]
fn layout_header_matches_the_constants() {
    let header =
        include_str!("../../../../../tests/fixtures/modules/native-page/src/frame-layout.h");
    let defined = |name: &str| -> usize {
        header
            .lines()
            .find_map(|l| {
                l.strip_prefix("#define ")?
                    .strip_prefix(name)?
                    .trim()
                    .parse()
                    .ok()
            })
            .unwrap_or_else(|| panic!("{name} missing from the layout header"))
    };
    for (name, want) in [
        ("NP_STATE_BYTES", STATE_BYTES),
        ("NP_OFF_VERSION", OFF_VERSION),
        ("NP_OFF_SIZE", OFF_SIZE),
        ("NP_OFF_TRACK", OFF_TRACK),
        ("NP_OFF_PARAMS", OFF_PARAMS),
        ("NP_CANVAS_BYTES", CANVAS_BYTES),
        ("NP_OFF_CANVAS_WIDTH", OFF_CANVAS_WIDTH),
        ("NP_OFF_CANVAS_HEIGHT", OFF_CANVAS_HEIGHT),
        ("NP_OFF_CANVAS_CALLS", OFF_CANVAS_CALLS),
        ("NP_OFF_WORD_COUNT", OFF_WORD_COUNT),
        ("NP_OFF_WORD_VALUES", OFF_WORD_VALUES),
        ("NP_OFF_LEVEL", OFF_LEVEL),
        ("NP_OFF_WORD_STEPS", OFF_WORD_STEPS),
    ] {
        assert_eq!(defined(name), want, "{name}");
    }
}

#[test]
fn a_tune_word_carries_its_step_and_its_stored_value() {
    let core = FakeCore::new();
    let mut t = table(&core, 0, 1);
    t.set_word_step(41, 8);
    let page = t.page(3, 1).unwrap();
    // word 0 is a tune-role word one stock unit up: stored as it is, with its step; word 1 is another parameter (step 0)
    let v = FakeView::new().set(41, 65 << 8).set(42, -6);
    let f = State::read(&v, page, 0);
    assert_eq!(*f.word_values(), [65 << 8, -6, 0, 0, 0, 0, 0, 0]);
    assert_eq!(*f.word_steps(), [8, 0, 0, 0, 0, 0, 0, 0]);
}
