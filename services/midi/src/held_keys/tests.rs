use super::*;

const IDS: KeyIds = KeyIds {
    first_push: 41,
    no: 12,
};
const DOWN: u32 = INPUT_FLAG_DOWN;
const UP_TAP: u32 = INPUT_FLAG_TAP;
const REPEAT: u32 = INPUT_FLAG_DOWN | INPUT_FLAG_REPEAT;

/// The answer to the last of these events.
fn after(events: &[(u32, u32)]) -> Press {
    let mut keys = HeldKeys::new();
    events
        .iter()
        .map(|&(code, flags)| keys.event(IDS, code, flags))
        .last()
        .expect("an event")
}

#[test]
fn a_new_press_of_a_data_knob_is_named_and_its_repeat_and_release_are_not() {
    assert_eq!(after(&[(41, DOWN)]), Press::Knob(0));
    assert_eq!(after(&[(48, DOWN)]), Press::Knob(7));
    assert_eq!(after(&[(41, DOWN), (41, REPEAT)]), Press::Other);
    assert_eq!(after(&[(41, DOWN), (41, UP_TAP)]), Press::Other);
    for other in [40, 49, 17, 70] {
        assert_eq!(after(&[(other, DOWN)]), Press::Other, "{other}");
    }
}

#[test]
fn a_tap_of_no_is_told_at_the_release() {
    assert_eq!(after(&[(12, DOWN)]), Press::Other);
    assert_eq!(after(&[(12, DOWN), (12, UP_TAP)]), Press::No);
}

#[test]
fn a_held_no_is_no_tap() {
    let held = REPEAT | INPUT_FLAG_HOLD;
    assert_eq!(
        after(&[(12, DOWN), (12, REPEAT), (12, held), (12, UP_TAP)]),
        Press::Other
    );
}

#[test]
fn no_with_another_key_is_no_tap() {
    // another key after NO, and one that was down before it
    assert_eq!(
        after(&[(12, DOWN), (26, DOWN), (26, UP_TAP), (12, UP_TAP)]),
        Press::Other
    );
    assert_eq!(after(&[(16, DOWN), (12, DOWN), (12, UP_TAP)]), Press::Other);
    assert_eq!(after(&[(40, DOWN), (12, DOWN), (12, UP_TAP)]), Press::Other);
    let func = INPUT_FLAG_FUNC;
    assert_eq!(
        after(&[(12, DOWN | func), (12, UP_TAP | func)]),
        Press::Other
    );
    // and alone again
    assert_eq!(
        after(&[(16, DOWN), (16, UP_TAP), (12, DOWN), (12, UP_TAP)]),
        Press::No
    );
}

#[test]
fn a_dropped_tap_stays_dropped() {
    let mut keys = HeldKeys::new();
    keys.event(IDS, 12, DOWN);
    keys.drop_tap();
    assert_eq!(keys.event(IDS, 12, UP_TAP), Press::Other);
}

#[test]
fn a_push_with_another_key_held_is_not_ours() {
    let func = INPUT_FLAG_FUNC;
    assert_eq!(
        after(&[(1, DOWN | func), (41, DOWN | func)]),
        Press::Other,
        "FUNC"
    );
    assert_eq!(
        after(&[(41, DOWN | func)]),
        Press::Other,
        "FUNC by its flag"
    );
    assert_eq!(after(&[(25, DOWN), (41, DOWN)]), Press::Other, "TRIG");
    assert_eq!(after(&[(12, DOWN), (41, DOWN)]), Press::Other, "NO");
    assert_eq!(after(&[(42, DOWN), (41, DOWN)]), Press::Other, "a knob");
    // and plain again after the release
    assert_eq!(
        after(&[(25, DOWN), (25, UP_TAP), (41, DOWN)]),
        Press::Knob(0)
    );
}
