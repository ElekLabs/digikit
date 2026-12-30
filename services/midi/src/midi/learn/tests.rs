//! The wiring of LEARN: the keys, the control word, the save and the light.
use super::*;
use crate::fake::{FakeFirmware, KEYS};
use crate::learn::{NO_SLOT, TIMEOUT};
use crate::mappings::{CC, SLOTS, STOCK};
use crate::midi::calls::ANY_SLOT;
use crate::stock_call::Set;
use dkrt_abi::binding::TargetId;
use dkrt_abi::profiles;
use dkrt_sdk::input::{INPUT_FLAG_DOWN, INPUT_FLAG_TAP};
use dkrt_sdk::proto::E_STATE;
use dkrt_sdk::E_TABLE_FULL;
use dkrt_test_support::FakeCore;

fn setup() -> (FakeCore, Midi<FakeFirmware>) {
    let mut core = FakeCore::new();
    core.device = profiles::DT2.id;
    let midi = Midi::new(FakeFirmware::default());
    midi.host.knob(36, 7);
    midi.host.codes.borrow_mut()[0] = 36;
    (core, midi)
}

fn push(core: &FakeCore, midi: &mut Midi<FakeFirmware>, knob: u32) -> bool {
    midi.learn_key(core, KEYS.first_push + knob, INPUT_FLAG_DOWN)
}

fn stage(core: &FakeCore, midi: &Midi<FakeFirmware>) -> Stage {
    midi.learn_state(core).expect("state").stage
}

#[test]
fn a_press_and_a_control_save_the_mapping_by_the_save_that_exists() {
    let (core, mut midi) = setup();
    midi.learn_start(&core).expect("start");
    assert!(!midi.host.word.catch([0xb0, 20, 1]), "no knob yet");
    assert!(push(&core, &mut midi, 0));
    assert!(midi.host.word.catch([0xb2, 20, 1]));
    midi.learn_tick(&core);
    let state = *midi.learn_state(&core).expect("state");
    assert_eq!((state.stage, state.reason), (Stage::Knob, 0));
    let mapping = *midi.host.mappings.record(usize::from(state.slot));
    assert_eq!(
        (mapping.source, mapping.number, mapping.code),
        (CC << 4 | 2, 20, 36)
    );
    assert_eq!(mapping.target_kind(), STOCK);
    assert_ne!(mapping.param.module.0, 0, "the check of the row");
    assert!(midi.revision() > 0);
}

#[test]
fn a_press_takes_the_key_and_tells_a_refusal_and_waits_for_no_control() {
    let (core, mut midi) = setup();
    assert!(!push(&core, &mut midi, 0), "off: stock keeps the key");
    midi.learn_start(&core).expect("start");
    midi.host.page_open.set(false);
    assert!(push(&core, &mut midi, 0));
    let state = *midi.learn_state(&core).expect("state");
    assert_eq!(
        (state.stage, state.reason, state.slot),
        (Stage::Knob, E_STATE, NO_SLOT)
    );
    assert!(!midi.host.word.catch([0xb0, 20, 1]));
}

#[test]
fn the_end_by_no_by_time_or_by_stop_leaves_no_control_waited_for() {
    for end in 0..3 {
        let (core, mut midi) = setup();
        midi.learn_start(&core).expect("start");
        push(&core, &mut midi, 0);
        match end {
            0 => {
                midi.learn_key(&core, KEYS.first_push, INPUT_FLAG_TAP);
                midi.learn_key(&core, KEYS.no, INPUT_FLAG_DOWN);
                assert!(!midi.learn_key(&core, KEYS.no, INPUT_FLAG_TAP));
            }
            1 => {
                midi.host.now.set(midi.host.now.get() + TIMEOUT);
                midi.learn_tick(&core);
            }
            _ => midi.learn_stop(&core).expect("stop"),
        }
        assert_eq!(stage(&core, &midi), Stage::Off, "{end}");
        assert!(!midi.host.word.catch([0xb0, 20, 1]), "{end}");
    }
}

#[test]
fn the_light_is_pulsed_while_learn_is_on() {
    let (core, mut midi) = setup();
    midi.learn_tick(&core);
    midi.learn_start(&core).expect("start");
    midi.learn_tick(&core);
    midi.learn_tick(&core);
    assert_eq!(*midi.host.pulses.borrow(), [BLINK_TICKS]);
}

#[test]
fn a_release_of_no_that_began_before_learn_does_not_end_it() {
    let (core, mut midi) = setup();
    midi.learn_key(&core, KEYS.no, INPUT_FLAG_DOWN);
    midi.learn_start(&core).expect("start");
    midi.learn_key(&core, KEYS.no, INPUT_FLAG_TAP);
    assert_eq!(stage(&core, &midi), Stage::Knob);
}

/// A press and release of data knob `knob`.
fn tap_knob(core: &FakeCore, midi: &mut Midi<FakeFirmware>, knob: u32) {
    assert!(push(core, midi, knob));
    midi.learn_key(core, KEYS.first_push + knob, INPUT_FLAG_TAP);
}

#[test]
fn a_push_of_another_knob_drops_the_control_that_came_for_the_one_before() {
    let (core, mut midi) = setup();
    midi.host.knob(37, 7);
    midi.host.codes.borrow_mut()[1] = 37;
    midi.learn_start(&core).expect("start");
    tap_knob(&core, &mut midi, 0);
    assert!(midi.host.word.catch([0xb0, 20, 1]), "caught for knob A");
    tap_knob(&core, &mut midi, 1);
    midi.learn_tick(&core);
    let state = *midi.learn_state(&core).expect("state");
    assert_eq!(
        (state.stage, state.slot, state.mapping.code),
        (Stage::Control, NO_SLOT, 37)
    );
    assert!(midi.host.mappings.record(0).is_empty(), "nothing saved");
}

#[test]
fn a_second_start_keeps_the_tap_of_no() {
    let (core, mut midi) = setup();
    midi.learn_start(&core).expect("start");
    midi.learn_key(&core, KEYS.no, INPUT_FLAG_DOWN);
    midi.learn_start(&core).expect("start again");
    midi.learn_key(&core, KEYS.no, INPUT_FLAG_TAP);
    assert_eq!(stage(&core, &midi), Stage::Off);
}

#[test]
fn a_module_that_goes_between_the_push_and_the_control_keeps_the_mapping_dead() {
    let (core, mut midi) = setup();
    let param = TargetId::new(10, 20);
    midi.host.codes.borrow_mut()[1] = 300;
    midi.host.sets.borrow_mut().insert(300, Set::Sound);
    midi.host.parameters.borrow_mut().push(param);
    core.parameter_codes.borrow_mut().insert((10, 20, 0), 300);
    midi.learn_start(&core).expect("start");
    tap_knob(&core, &mut midi, 1);
    core.parameter_codes.borrow_mut().clear();
    assert!(midi.host.word.catch([0xb0, 20, 1]));
    midi.learn_tick(&core);
    let state = *midi.learn_state(&core).expect("state");
    assert_eq!((state.stage, state.reason), (Stage::Knob, 0));
    assert_eq!(
        midi.host.mappings.record(usize::from(state.slot)).param,
        param
    );
    midi.refresh(&core);
    assert_eq!(midi.host.mappings.live(usize::from(state.slot)), 0);
}

#[test]
fn a_full_table_is_told_and_learn_goes_on() {
    let (core, mut midi) = setup();
    midi.learn_start(&core).expect("start");
    tap_knob(&core, &mut midi, 0);
    let mut mapping = midi.learn_state(&core).expect("state").mapping;
    mapping.source = CC << 4;
    for number in 0..SLOTS as u16 {
        mapping.number = number;
        midi.save(&core, &mapping, ANY_SLOT).expect("a free slot");
    }
    assert!(midi.host.word.catch([0xb1, 20, 1]));
    midi.learn_tick(&core);
    let state = *midi.learn_state(&core).expect("state");
    assert_eq!(
        (state.stage, state.reason, state.slot),
        (Stage::Knob, E_TABLE_FULL, NO_SLOT)
    );
}
