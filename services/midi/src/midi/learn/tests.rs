//! The wiring of LEARN: the keys, the control word, the save and the light.
use super::*;
use crate::fake::{control, FakeFirmware, KEYS};
use crate::learn::{Learn, LearnState, NO_SLOT, TIMEOUT, UNHEARD};
use crate::mappings::{ACTION, CC, NOTE, SLOTS, STOCK};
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

/// The state as a reader or (`shown`) what shows LEARN gets it.
fn ask(core: &FakeCore, midi: &mut Midi<FakeFirmware>, shown: bool) -> LearnState {
    let mut state = *Learn::new().state();
    midi.learn_read(core, shown, &mut state).expect("state");
    state
}

fn read(core: &FakeCore, midi: &mut Midi<FakeFirmware>) -> LearnState {
    ask(core, midi, false)
}

/// The stage without asking the service, which would count as showing LEARN.
fn stage(midi: &Midi<FakeFirmware>) -> Stage {
    midi.learn.stage()
}

#[test]
fn a_press_and_a_control_save_the_mapping_by_the_save_that_exists() {
    let (core, mut midi) = setup();
    midi.learn_start(&core).expect("start");
    assert!(
        !midi.host.word.catch(&control([0xb0, 20, 1])),
        "no knob yet"
    );
    assert!(push(&core, &mut midi, 0));
    assert!(midi.host.word.catch(&control([0xb2, 20, 1])));
    midi.learn_tick(&core);
    let state = read(&core, &mut midi);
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
    let state = read(&core, &mut midi);
    assert_eq!(
        (state.stage, state.reason, state.slot),
        (Stage::Knob, E_STATE, NO_SLOT)
    );
    assert!(!midi.host.word.catch(&control([0xb0, 20, 1])));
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
        assert_eq!(stage(&midi), Stage::Off, "{end}");
        assert!(!midi.host.word.catch(&control([0xb0, 20, 1])), "{end}");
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
    assert_eq!(stage(&midi), Stage::Knob);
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
    assert!(
        midi.host.word.catch(&control([0xb0, 20, 1])),
        "caught for knob A"
    );
    tap_knob(&core, &mut midi, 1);
    midi.learn_tick(&core);
    let state = read(&core, &mut midi);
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
    assert_eq!(stage(&midi), Stage::Off);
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
    assert!(midi.host.word.catch(&control([0xb0, 20, 1])));
    midi.learn_tick(&core);
    let state = read(&core, &mut midi);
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
    let mut mapping = read(&core, &mut midi).mapping;
    for k in 0..SLOTS as u16 {
        mapping.source = CC << 4 | (k / 32) as u8;
        mapping.number = 40 + k % 32;
        midi.add(&core, &mapping).expect("a free slot");
    }
    assert!(midi.host.word.catch(&control([0xb1, 20, 1])));
    midi.learn_tick(&core);
    let state = read(&core, &mut midi);
    assert_eq!(
        (state.stage, state.reason, state.slot),
        (Stage::Knob, E_TABLE_FULL, NO_SLOT)
    );
}

/// UI passes of 20 ms for `blocks`, what shows LEARN asking in each one, or only a reader.
fn run(core: &FakeCore, midi: &mut Midi<FakeFirmware>, blocks: u32, asked: bool) {
    for _ in 0..blocks / 30 {
        midi.host.now.set(midi.host.now.get() + 30);
        midi.learn_tick(core);
        ask(core, midi, asked);
    }
}

#[test]
fn learn_ends_when_what_shows_it_stops_asking_also_while_others_read_it() {
    let (core, mut midi) = setup();
    midi.learn_start(&core).expect("start");
    push(&core, &mut midi, 0);
    run(&core, &mut midi, 3 * UNHEARD, true);
    assert_eq!(stage(&midi), Stage::Control, "shown: it stays");
    run(&core, &mut midi, UNHEARD - 60, false);
    assert_eq!(stage(&midi), Stage::Control);
    run(&core, &mut midi, 90, false);
    assert_eq!(stage(&midi), Stage::Off);
    assert!(!midi.host.word.catch(&control([0xb0, 20, 1])));
}

#[test]
fn the_state_marks_the_open_page_while_learn_is_on() {
    let (core, mut midi) = setup();
    assert_eq!(read(&core, &mut midi).page, 0, "off");
    midi.learn_start(&core).expect("start");
    midi.host.number.set(4);
    assert_eq!(ask(&core, &mut midi, true).page, 5);
    midi.host.page_open.set(false);
    assert_eq!(read(&core, &mut midi).page, 0, "none open");
}

#[test]
fn a_ui_task_that_was_held_does_not_end_learn() {
    let (core, mut midi) = setup();
    midi.learn_start(&core).expect("start");
    midi.host.now.set(midi.host.now.get() + 4 * UNHEARD);
    midi.learn_tick(&core);
    assert_eq!(stage(&midi), Stage::Knob);
}

#[test]
fn a_pair_that_is_learned_again_keeps_the_range_it_has() {
    let (core, mut midi) = setup();
    midi.learn_start(&core).expect("start");
    let learn = |midi: &mut Midi<FakeFirmware>| {
        push(&core, midi, 0);
        assert!(midi.host.word.catch(&control([0xb0, 20, 1])));
        midi.learn_tick(&core);
        midi.learn_key(&core, KEYS.first_push, INPUT_FLAG_TAP);
        read(&core, midi)
    };
    let slot = usize::from(learn(&mut midi).slot);
    let mut row = [crate::midi::calls::Row {
        mapping: crate::mappings::Mapping::NONE,
        slot: 0,
        state: 0,
        reserved: 0,
    }];
    midi.list(&core, slot as u32, &mut row).expect("the list");
    let narrow = crate::mappings::Mapping {
        to: 64,
        ..row[0].mapping
    };
    midi.change(&core, &row[0], &narrow).expect("a change");
    let again = learn(&mut midi);
    assert_eq!((usize::from(again.slot), again.reason), (slot, 0));
    assert_eq!(*midi.host.mappings.record(slot), narrow);
}

#[test]
fn a_note_is_learned_for_an_action_and_its_release_goes_to_the_firmware() {
    let (core, mut midi) = setup();
    let action = TargetId::new(7, 8);
    midi.learn_action(&core, action).expect("start");
    assert!(midi.host.word.catch(&control([0x92, 60, 100])));
    midi.learn_tick(&core);
    let state = read(&core, &mut midi);
    assert_eq!((state.stage, state.reason), (Stage::Knob, 0));
    let slot = usize::from(state.slot);
    let m = midi.host.mappings.record(slot);
    assert_eq!(
        (m.source, m.number, m.target, m.param),
        (NOTE << 4 | 2, 60, ACTION << 5, action)
    );
    midi.host.mappings.set_live(slot, 1);
    let limits = crate::stock_call::limits(core.device_id()).unwrap();
    let receiver = crate::receive::Receiver {
        sources: &crate::source::Sources::new(),
        word: midi.host.word,
        mappings: midi.host.mappings,
        calls: midi.host.calls,
    };
    assert!(!receiver.receive([0x82, 60, 0], &midi.host, Some(limits)));
}
