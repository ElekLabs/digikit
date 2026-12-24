use super::*;
use crate::{KnobMotion, TurnStep, ValueUnit};
extern crate std;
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
fn the_stepped_feel_is_class_d_in_plain_integers_on_every_device() {
    let class_d = TurnCurve::new(
        false,
        TurnStep::new(0, 6, 1, false),
        TurnStep::new(0, 6, 4, false),
        1,
        8,
    );
    for device in [1, 2, 3] {
        let stepped = curve_of_feel(device, FEEL_STEPPED).expect("a known device");
        assert_eq!(stepped.unit(), ValueUnit::Integer);
        assert_eq!(stepped, class_d.in_integers());
        assert_eq!(curve_of_feel(device, ROW_ONOFF), curve(device, ROW_ONOFF));
    }
    assert_eq!(curve_of_feel(99, FEEL_STEPPED), None);
}

#[test]
fn the_codes_of_runtime_0_20_3_are_the_stepped_feel() {
    for code in [0x100, 0x101, 0x102] {
        assert_eq!(curve_of_feel(1, code), stepped(1), "code {code:#x}");
    }
    assert_eq!(curve_of_feel(1, 0xff), None);
    assert_eq!(curve_of_feel(1, 0x104), None);
}

/// The counts of each event, in order, on one knob with no time between them (no refill), starting at 50: the value after each.
fn values(events: &[(i32, bool)]) -> std::vec::Vec<i32> {
    let curve = stepped(1).unwrap();
    let mut motion = KnobMotion::new();
    let mut value = 50;
    events
        .iter()
        .map(|&(counts, pushed)| {
            value = motion.turn(0, &curve, counts, pushed, value, 0..=127);
            value
        })
        .collect()
}

/// The number of the single-count events (1 first) after which the value changed.
fn steps_at(counts: i32, events: usize) -> std::vec::Vec<usize> {
    let after = values(&std::vec![(counts, false); events]);
    let mut last = 50;
    let mut at = std::vec::Vec::new();
    for (i, &v) in after.iter().enumerate() {
        if v != last {
            at.push(i + 1);
            last = v;
        }
    }
    at
}

/// The measured sequences of finding 201 section 7.
#[test]
fn from_rest_the_first_step_takes_14_counts_and_a_steady_turn_22_a_step() {
    assert_eq!(steps_at(1, 60), [14, 36, 58]);
    assert_eq!(steps_at(-1, 36), [14, 36]);
}

#[test]
fn a_pushed_turn_swallows_one_count_from_rest_and_then_steps_four() {
    assert_eq!(values(&[(1, true), (1, true)]), [50, 54]);
}

#[test]
fn an_event_from_rest_is_swallowed_whole_and_a_later_one_steps_for_all_its_counts() {
    assert_eq!(values(&[(20, false), (18, false)]), [50, 53]);
}

#[test]
fn a_change_of_direction_drops_the_counts_of_the_part_step() {
    // 8 counts open the knob, 5 make no step, and the other way needs its own 6
    let mut events = std::vec![(8, false), (5, false)];
    events.extend([(-1, false); 6]);
    assert_eq!(values(&events), [50, 50, 50, 50, 50, 50, 50, 49]);
}
