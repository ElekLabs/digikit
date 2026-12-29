//! The wiring of LEARN: the keys, the control word, the save and the light.
use super::*;
use crate::fake::{FakeFirmware, KEYS};
use crate::learn::{NO_SLOT, TIMEOUT};
use crate::mappings::{CC, STOCK};
use dkrt_abi::profiles;
use dkrt_sdk::input::{INPUT_FLAG_DOWN, INPUT_FLAG_TAP};
use dkrt_sdk::proto::E_STATE;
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

#[test]
fn the_owner_made_in_place_is_the_owner_that_new_makes() {
    let mut slot = core::mem::MaybeUninit::<Midi<FakeFirmware>>::uninit();
    // SAFETY: bytes of a slot that holds nothing: what was there before does not count
    unsafe { slot.as_mut_ptr().write_bytes(0xff, 1) };
    let made = Midi::new_in(FakeFirmware::default(), &mut slot);
    // every field by name: a new one does not compile until it is compared here
    let Midi {
        host: _,
        stored,
        revision,
        serial,
        machines,
        stale,
        learn,
        keys,
    } = Midi::new(FakeFirmware::default());
    assert_eq!(
        (made.stored, made.revision, made.serial, made.machines),
        (stored, revision, serial, machines)
    );
    assert_eq!(made.stale, stale);
    assert_eq!((&made.learn, &made.keys), (&learn, &keys));
}
