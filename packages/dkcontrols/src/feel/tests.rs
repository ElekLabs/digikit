use super::*;
use crate::TurnStep;
use dkrt_sdk::rows::{ROW_COUNT, ROW_SLOT};

/// The `DK_ROW_*` values, one role each.
fn roles() -> impl Iterator<Item = u32> {
    0..ROW_COUNT as u32
}

/// The classes of docs/findings/201-stock-encoder-filter.md section 2, written out independently of the device files: (nolock, normal, coarse) of the `(p0, div, step, x256)` triples.
fn class_b() -> (bool, TurnStep, TurnStep) {
    (
        true,
        TurnStep::new(2, 3, 1, true),
        TurnStep::new(2, 3, 4, true),
    )
}
fn class_d() -> (bool, TurnStep, TurnStep) {
    (
        false,
        TurnStep::new(0, 6, 1, true),
        TurnStep::new(0, 6, 4, true),
    )
}
fn class_a() -> (bool, TurnStep, TurnStep) {
    (
        true,
        TurnStep::new(18, 1, 1, false),
        TurnStep::new(2, 3, 1, true),
    )
}
fn class_x3() -> (bool, TurnStep, TurnStep) {
    (
        false,
        TurnStep::new(1, 4, 1, false),
        TurnStep::new(1, 4, 4, false),
    )
}

/// What a role gets on every device: the class, the factors of the counts of a normal and a coarse event (section 2: B 1 and 4, D 1 and 8, A 1 and 3, or 12 on the device with id 3, X3 1 and 4)
/// and the words of a stock unit (the slot row holds whole slots).
fn expected(role: u32, tune_coarse: i32) -> TurnCurve {
    let (class, mult, coarse, scale) = match role {
        3 | 5 => (class_d(), 1, 8, 1),
        4 => (class_a(), 1, tune_coarse, 1),
        ROW_SLOT => (class_x3(), 1, 4, 256),
        _ => (class_b(), 1, 4, 1),
    };
    TurnCurve::new(class.0, class.1, class.2, mult, coarse).with_word_scale(scale)
}

#[test]
fn every_device_gives_every_role_its_class() {
    // Classes A, B and D are stock on every image; the slot class X3 is stock on the DT2 and DN2 only: on the Syntakt (id 3, no X3 row, finding 201 section 3) it is our decision.
    // the device ids of the device files: 1 and 2 give the tune a coarse factor of 3, 3 gives it 12
    for (device, tune) in [(1, 3), (2, 3), (3, 12)] {
        for role in roles() {
            assert_eq!(
                curve(device, role),
                Some(expected(role, tune)),
                "device {device} role {role}"
            );
        }
    }
}

#[test]
fn a_role_past_the_table_or_a_device_without_data_has_no_curve() {
    assert_eq!(curve(1, ROW_COUNT as u32), None);
    assert_eq!(curve(99, 0), None);
}

/// The Syntakt has no sample-slot row in its firmware (finding 201 section 3): its slot role takes the class X3 by our decision, not by a firmware fact.
#[test]
fn the_syntakt_slot_role_takes_x3_by_digikit_decision() {
    assert_eq!(curve(3, ROW_SLOT), Some(expected(ROW_SLOT, 12)));
}

#[test]
fn the_three_digikit_feels_resolve_to_their_constructors_and_a_role_does_not() {
    assert_eq!(curve_of_feel(FEEL_DETENT), Some(TurnCurve::detent()));
    assert_eq!(curve_of_feel(FEEL_CHOICE), Some(TurnCurve::choice(3)));
    assert_eq!(curve_of_feel(FEEL_SWITCH), Some(TurnCurve::switch()));
    assert_eq!(curve_of_feel(0), None);
}
