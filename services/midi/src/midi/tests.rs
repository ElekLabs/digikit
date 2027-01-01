use super::actions::{actions, Action};
use super::fire::{run_actions, run_values};
use super::list::{Row, ABSENT, UNKNOWN, WORKS};
use super::*;
use crate::fake::{control, FakeFirmware};
use crate::mappings::{Mapping, ACTION, CC, MODULE, NOTE, NRPN, STOCK};
use crate::receive::Receiver;
use crate::route::{route, Hit};
use crate::source::Sources;
use crate::stock_call::{limits, Set};
use dkrt_abi::binding::TargetId;
use dkrt_abi::profiles;
use dkrt_sdk::{E_CHANGED, E_CONTRACT, E_EXISTS, E_RANGE, E_RUNTIME, E_TABLE_FULL, E_UNMAPPABLE};
use dkrt_test_support::FakeCore;
use std::vec::Vec;

const NONE: [u32; 0] = [];
const KNOB: TargetId = TargetId::new(10, 20);
/// The key of KNOB on track 0 in `FakeCore::parameter_codes`.
const ON_TRACK_0: (u32, u32, u32) = (10, 20, 0);

fn core(device: u32) -> FakeCore {
    let mut core = FakeCore::new();
    core.device = device;
    core
}

fn midi() -> Midi<FakeFirmware> {
    let midi = Midi::new(FakeFirmware::default());
    midi.host.knob(36, 7);
    midi
}

/// The control change number of the `k`th mapping of a full table, one that is a knob of its own: 40 to 71.
fn table_number(k: u16) -> u16 {
    40 + k % 32
}

/// The row a caller saw in `slot`.
fn seen(slot: u8, mapping: Mapping) -> Row {
    Row {
        mapping,
        slot,
        state: 0,
        reserved: 0,
    }
}

/// The live job runs, or is done; each call of `job(_, true)` is a new one.
fn job(core: &FakeCore, runs: bool) {
    if runs {
        core.live_serial.set(core.live_serial.get() + 1);
    }
    core.live_job.set([if runs { 1 } else { 2 }, 0, 0, 0, 0]);
}

/// CC 20 on channel 1 for a knob of `target` on `track`.
fn mapping(target: u8, track: u8) -> Mapping {
    let stock = target == STOCK;
    Mapping {
        number: 20,
        source: CC << 4,
        target: target << 5 | track,
        from: 0,
        to: 127,
        code: if stock { 36 } else { 0 },
        param: if stock { TargetId::new(0, 0) } else { KNOB },
    }
}

/// A module knob at code 300 on track 0, with its machine.
fn module_knob(core: &FakeCore, midi: &Midi<FakeFirmware>) {
    core.parameter_codes.borrow_mut().insert(ON_TRACK_0, 300);
    core.track_types.borrow_mut().insert(0, 16);
    midi.host.sets.borrow_mut().insert(300, Set::Sound);
}

fn live_turns(midi: &Midi<FakeFirmware>) -> Vec<(u32, u8)> {
    let mappings = midi.host.mappings;
    let mut from = 0;
    std::iter::from_fn(|| {
        let (slot, a) = route(mappings, from, &control([0xb0, 20, 1]))?;
        from = slot + 1;
        let Hit::Turn(a) = a else { return None };
        Some((a.code, a.machine))
    })
    .collect()
}

fn codes(midi: &Midi<FakeFirmware>) -> Vec<u32> {
    live_turns(midi).iter().map(|&(code, _)| code).collect()
}

fn rows(core: &FakeCore, midi: &mut Midi<FakeFirmware>) -> Vec<Row> {
    let none = Row {
        mapping: Mapping::NONE,
        slot: 0,
        state: 0,
        reserved: 0,
    };
    let mut out = [none; 64];
    let count = midi.list(core, 0, &mut out).unwrap();
    out[..count as usize].to_vec()
}

fn states(core: &FakeCore, midi: &mut Midi<FakeFirmware>) -> Vec<(u8, u8)> {
    rows(core, midi).iter().map(|r| (r.slot, r.state)).collect()
}

fn stored(core: &FakeCore) -> Vec<u8> {
    core.settings.borrow()[0].1.clone()
}

#[test]
fn a_saved_stock_knob_is_live_after_the_tick_and_its_row_saves_again() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    assert_eq!(midi.add(&core, &mapping(STOCK, 0)), Ok(0));
    assert_eq!(codes(&midi), NONE);
    assert_eq!(states(&core, &mut midi), [(0, ABSENT)]);
    midi.refresh(&core);
    assert_eq!(codes(&midi), [36]);
    assert_eq!(states(&core, &mut midi), [(0, WORKS)]);
    let row = rows(&core, &mut midi)[0];
    let before = stored(&core);
    assert_eq!(midi.add(&core, &row.mapping), Ok(0));
    assert_eq!(midi.change(&core, &row, &row.mapping), Ok(0));
    assert_eq!(stored(&core), before);
    assert_eq!(midi.delete(&core, &row), Ok(()));
    assert_eq!(codes(&midi), NONE);
    assert_eq!(states(&core, &mut midi), []);
}

#[test]
fn a_stock_knob_of_another_machine_is_not_there_and_the_revision_says_so() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.host.knob(36, 2);
    core.track_types.borrow_mut().insert(0, 2);
    midi.add(&core, &mapping(STOCK, 0)).unwrap();
    midi.refresh(&core);
    midi.refresh(&core);
    assert_eq!(states(&core, &mut midi), [(0, WORKS)]);
    let seen = midi.revision();
    core.track_types.borrow_mut().insert(0, 3);
    midi.refresh(&core);
    assert_ne!(midi.revision(), seen);
    assert_eq!(states(&core, &mut midi), [(0, ABSENT)]);
}

#[test]
fn a_mapping_made_for_another_knob_at_the_code_is_refused() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.add(&core, &mapping(STOCK, 0)).unwrap();
    let old = rows(&core, &mut midi)[0].mapping;
    midi.host.knob(36, 8);
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE, "dead, and still listed");
    assert_eq!(states(&core, &mut midi), [(0, ABSENT)]);
    assert_eq!(midi.add(&core, &old), Err(E_UNMAPPABLE));
    assert_eq!(midi.change(&core, &seen(0, old), &old), Err(E_UNMAPPABLE));
    assert_eq!(rows(&core, &mut midi).len(), 1);
}

#[test]
fn a_slot_is_changed_in_a_full_table_and_never_to_what_another_holds() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    let at = |k: u16| Mapping {
        number: table_number(k),
        source: CC << 4 | (k / 32) as u8,
        ..mapping(STOCK, 0)
    };
    for k in 0..64 {
        assert_eq!(midi.add(&core, &at(k)), Ok(u32::from(k)));
    }
    assert_eq!(midi.add(&core, &at(100)), Err(E_TABLE_FULL));
    let five = rows(&core, &mut midi)[5];
    assert_eq!(midi.change(&core, &five, &at(100)), Ok(5), "another source");
    assert_eq!(rows(&core, &mut midi)[5].mapping.source, at(100).source);
    // the source and knob of slot 5 for slot 7: nobody saw slot 5, so it stays and nothing is written
    let seven = rows(&core, &mut midi)[7];
    let before = stored(&core);
    assert_eq!(midi.change(&core, &seven, &at(100)), Err(E_EXISTS));
    assert_eq!(stored(&core), before);
    assert_eq!(rows(&core, &mut midi).len(), 64);
    let outside = seen(64, at(101));
    assert_eq!(midi.change(&core, &outside, &at(101)), Err(E_RANGE));
    assert_eq!(midi.delete(&core, &outside), Err(E_RANGE));
}

#[test]
fn a_record_that_cannot_be_used_stays_as_it_is_until_it_is_deleted() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    let good = mapping(STOCK, 0);
    // damaged: a value above 127 and a code above 511; of a later version: another target, another source
    let unknown = [
        Mapping { from: 200, ..good },
        Mapping { code: 600, ..good },
        Mapping {
            target: 4 << 5,
            ..good
        },
        Mapping {
            source: 5 << 4,
            number: 9000,
            ..good
        },
        Mapping {
            target: STOCK << 5 | 31,
            ..good
        },
    ];
    let mut saved = [Mapping::NONE; 64];
    saved[..unknown.len()].copy_from_slice(&unknown);
    // SAFETY: the records as bytes
    let bytes = unsafe {
        std::slice::from_raw_parts(saved.as_ptr().cast::<u8>(), std::mem::size_of_val(&saved))
    };
    core.settings
        .borrow_mut()
        .push((b"midi.map".to_vec(), bytes.to_vec()));
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE);
    assert!(midi.host.objects.borrow().is_empty());
    let listed = rows(&core, &mut midi);
    assert_eq!(
        listed.iter().map(|r| r.mapping).collect::<Vec<_>>(),
        unknown
    );
    assert!(listed.iter().all(|r| r.state == UNKNOWN));
    assert_eq!(midi.add(&core, &good), Ok(5), "not over them");
    for (slot, row) in (0..5).zip(&listed) {
        assert_eq!(midi.change(&core, row, &good), Err(E_RUNTIME), "{slot}");
    }
    assert_eq!(stored(&core)[..80], bytes[..80]);
    midi.refresh(&core);
    assert_eq!(codes(&midi), [36], "the rest of the table works");
    assert_eq!(midi.delete(&core, &listed[2]), Ok(()));
    assert_eq!(rows(&core, &mut midi).len(), 5);
}

#[test]
fn a_kind_that_is_reserved_is_not_saved() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    let good = mapping(STOCK, 0);
    for m in [
        Mapping {
            source: 5 << 4,
            ..good
        },
        Mapping {
            target: 4 << 5,
            ..good
        },
    ] {
        assert_eq!(midi.add(&core, &m), Err(E_CONTRACT));
    }
    assert!(core.settings.borrow().is_empty());
}

#[test]
fn a_module_knob_is_dead_from_let_go_until_the_job_is_over() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    module_knob(&core, &midi);
    midi.add(&core, &mapping(MODULE, 0)).unwrap();
    midi.refresh(&core);
    midi.refresh(&core);
    assert_eq!(codes(&midi), [300]);
    job(&core, true);
    assert_eq!(Provider::<FakeCore>::can_detach(&midi, &core), Ok(()));
    assert_eq!(codes(&midi), [300], "a question changes nothing");
    let seen = midi.revision();
    assert_eq!(Provider::<FakeCore>::let_go(&mut midi, &core), Step::Done);
    assert_eq!(codes(&midi), NONE, "before the module's rows go");
    assert_ne!(midi.revision(), seen);
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE);
    core.parameter_codes.borrow_mut().clear();
    job(&core, false);
    midi.refresh(&core);
    assert_eq!(states(&core, &mut midi), [(0, ABSENT)]);
    // the module again, with another code
    job(&core, true);
    core.parameter_codes.borrow_mut().insert(ON_TRACK_0, 301);
    job(&core, false);
    let seen = midi.revision();
    midi.refresh(&core);
    assert_eq!(codes(&midi), [301]);
    assert_ne!(midi.revision(), seen);
}

#[test]
fn a_module_knob_follows_the_machine_of_its_track() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    core.track_types.borrow_mut().insert(0, 0);
    // saved while the track has another machine
    midi.add(&core, &mapping(MODULE, 0)).unwrap();
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE);
    module_knob(&core, &midi);
    // one pass sees the other machine, the next looks the code up
    midi.refresh(&core);
    midi.refresh(&core);
    assert_eq!(live_turns(&midi), [(300, 16)]);
}

#[test]
fn a_new_machine_is_seen_with_every_slot_on_one_track() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    core.track_types.borrow_mut().insert(0, 0);
    for k in 0..64 {
        let m = Mapping {
            number: table_number(k),
            source: CC << 4 | (k / 32) as u8,
            ..mapping(MODULE, 0)
        };
        midi.add(&core, &m).unwrap();
    }
    midi.refresh(&core);
    midi.refresh(&core);
    module_knob(&core, &midi);
    let seen = midi.revision();
    midi.refresh(&core);
    assert_ne!(midi.revision(), seen);
    midi.refresh(&core);
    assert!(states(&core, &mut midi).iter().all(|&(_, s)| s == WORKS));
}

#[test]
fn a_barred_syntakt_track_is_refused_before_any_call() {
    let (core, mut midi) = (core(profiles::ST.id), midi());
    for track in 8..=12 {
        for target in [STOCK, MODULE] {
            let refused = midi.add(&core, &mapping(target, track));
            assert_eq!(refused, Err(E_RANGE), "track {track}");
        }
    }
    assert!(midi.host.objects.borrow().is_empty());
    assert_eq!(midi.add(&core, &mapping(STOCK, 7)), Ok(0));
}

#[test]
fn a_knob_of_a_stub_set_or_no_knob_is_refused_and_nothing_is_saved() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.host.sets.borrow_mut().clear();
    let stub = midi.add(&core, &mapping(STOCK, 0));
    assert_eq!(stub, Err(E_UNMAPPABLE));
    let none = Mapping {
        code: 500,
        ..mapping(STOCK, 0)
    };
    assert_eq!(midi.add(&core, &none), Err(E_UNMAPPABLE));
    assert!(core.settings.borrow().is_empty());
}

#[test]
fn a_call_in_flight_keeps_the_service_and_its_module_knobs_still_die() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    module_knob(&core, &midi);
    midi.add(&core, &mapping(MODULE, 0)).unwrap();
    midi.refresh(&core);
    midi.host.calls.begin();
    assert!(Provider::<FakeCore>::can_stop(&midi, &core).is_err());
    assert_eq!(
        Provider::<FakeCore>::let_go(&mut midi, &core),
        Step::Pending
    );
    assert_eq!(codes(&midi), NONE);
    midi.host.calls.end();
    assert_eq!(Provider::<FakeCore>::let_go(&mut midi, &core), Step::Done);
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

#[test]
fn a_write_over_a_row_that_changed_is_refused_and_writes_nothing() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.add(&core, &mapping(STOCK, 0)).unwrap();
    // two callers read the same row; the first changes it
    let row = rows(&core, &mut midi)[0];
    let first = Mapping {
        to: 64,
        ..row.mapping
    };
    assert_eq!(midi.change(&core, &row, &first), Ok(0));
    assert_eq!(midi.change(&core, &row, &first), Ok(0), "asked again");
    let (before, revision) = (stored(&core), midi.revision());
    let second = Mapping {
        to: 32,
        ..row.mapping
    };
    assert_eq!(midi.change(&core, &row, &second), Err(E_CHANGED));
    assert_eq!(midi.delete(&core, &row), Err(E_CHANGED));
    assert_eq!((stored(&core), midi.revision()), (before, revision));
    // the slot and the record count, not the state
    let now = rows(&core, &mut midi)[0];
    let other_state = Row {
        state: UNKNOWN,
        ..now
    };
    assert_eq!(midi.delete(&core, &other_state), Ok(()));
    // an empty slot: a delete has nothing to do, a change has nothing to replace
    assert_eq!(midi.delete(&core, &row), Ok(()));
    assert_eq!(midi.change(&core, &now, &second), Err(E_CHANGED));
    assert_eq!(rows(&core, &mut midi), []);
    // the slot used again by an equal record is the mapping that was seen
    midi.add(&core, &row.mapping).unwrap();
    assert_eq!(midi.delete(&core, &row), Ok(()));
    assert_eq!(rows(&core, &mut midi), []);
}

#[test]
fn a_mapping_that_is_added_again_keeps_the_range_it_has() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.add(&core, &mapping(STOCK, 0)).unwrap();
    let row = rows(&core, &mut midi)[0];
    let narrow = Mapping {
        to: 64,
        ..row.mapping
    };
    midi.change(&core, &row, &narrow).unwrap();
    let before = stored(&core);
    assert_eq!(midi.add(&core, &row.mapping), Ok(0));
    assert_eq!(stored(&core), before);
}

const ACT: TargetId = TargetId::new(7, 8);

/// `ACT` is an action of a loaded module.
fn load_action(core: &FakeCore) {
    let mut row = dkrt_abi::binding::ActionRow::EMPTY;
    row.target = ACT;
    core.set_actions(&[row]);
}

fn action_of(source: u8, number: u16) -> Mapping {
    Mapping {
        number,
        source,
        target: ACTION << 5,
        param: ACT,
        ..Mapping::NONE
    }
}

/// One message as the MIDI task takes it.
fn send(core: &FakeCore, midi: &Midi<FakeFirmware>, message: [u8; 3]) -> bool {
    Receiver {
        sources: &Sources::new(),
        word: midi.host.word,
        mappings: midi.host.mappings,
        calls: midi.host.calls,
    }
    .receive(message, &midi.host, limits(core.device_id()))
}

/// One UI pass: the owner's tick, then the actions.
fn pass(core: &FakeCore, midi: &mut Midi<FakeFirmware>) {
    midi.tick(core, tick_phase::EARLY);
    run_actions(midi.host.mappings, core);
}

/// A service with the action of `source` and `number` live.
fn with_action(source: u8, number: u16) -> (FakeCore, Midi<FakeFirmware>) {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    load_action(&core);
    midi.add(&core, &action_of(source, number)).unwrap();
    midi.refresh(&core);
    (core, midi)
}

#[test]
fn a_note_runs_its_action_once_a_tick_and_takes_only_its_own_release() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.add(&core, &action_of(NOTE << 4, 60)).unwrap();
    midi.refresh(&core);
    assert!(!send(&core, &midi, [0x90, 60, 100]), "no module yet");
    load_action(&core);
    midi.stale = true;
    midi.refresh(&core);
    assert!(
        !send(&core, &midi, [0x80, 60, 0]),
        "its note on was not taken"
    );
    assert!(!send(&core, &midi, [0x90, 61, 100]));
    assert!(!send(&core, &midi, [0x91, 60, 100]));
    assert!(send(&core, &midi, [0x90, 60, 100]));
    assert!(send(&core, &midi, [0x90, 60, 0]), "velocity 0 releases");
    assert!(!send(&core, &midi, [0x80, 60, 0]));
    assert!(send(&core, &midi, [0x90, 60, 100]));
    pass(&core, &mut midi);
    assert_eq!(core.fired(), [(ACT, 0, true), (ACT, 0, false)]);
    pass(&core, &mut midi);
    assert_eq!(core.fired().len(), 2, "asked once");
    assert!(send(&core, &midi, [0x80, 60, 0]));
    assert!(!midi.host.calls.busy());
}

#[test]
fn the_release_goes_to_the_firmware_when_its_mapping_is_not_the_one_that_took_the_note() {
    for gone in 0..3 {
        let (core, mut midi) = with_action(NOTE << 4, 60);
        assert!(send(&core, &midi, [0x90, 60, 100]));
        let row = rows(&core, &mut midi)[0];
        match gone {
            0 => midi.delete(&core, &row).unwrap(),
            1 => {
                let other = Mapping {
                    number: 61,
                    ..row.mapping
                };
                midi.change(&core, &row, &other).unwrap();
            }
            // the module of the action goes: the slot is dead
            _ => {
                Provider::<FakeCore>::let_go(&mut midi, &core);
            }
        }
        assert!(!send(&core, &midi, [0x80, 60, 0]), "{gone}");
    }
}

#[test]
fn a_project_that_changes_keeps_the_note_that_is_held() {
    let (core, mut midi) = with_action(NOTE << 4, 60);
    assert!(send(&core, &midi, [0x90, 60, 100]));
    job(&core, true);
    midi.refresh(&core);
    job(&core, false);
    midi.refresh(&core);
    assert!(send(&core, &midi, [0x80, 60, 0]));
}

/// The words of the status table go back to the firmware before the file goes, so a service that was loaded anew is what can see the release.
#[test]
fn a_service_loaded_anew_does_not_take_the_release_of_a_note_of_the_one_before() {
    let (core, midi) = with_action(NOTE << 4, 60);
    assert!(send(&core, &midi, [0x90, 60, 100]));
    let mut new = self::midi();
    new.refresh(&core);
    assert!(!send(&core, &new, [0x80, 60, 0]));
}

/// A module goes and another one is there: the slot is dead, then live again.
fn reload(core: &FakeCore, midi: &mut Midi<FakeFirmware>) {
    Provider::<FakeCore>::let_go(midi, core);
    midi.refresh(core);
}

#[test]
fn a_note_held_over_a_reload_does_not_take_the_release_of_a_note_of_the_firmware() {
    let (core, mut midi) = with_action(NOTE << 4, 60);
    assert!(send(&core, &midi, [0x90, 60, 100]));
    Provider::<FakeCore>::let_go(&mut midi, &core);
    assert!(!send(&core, &midi, [0x80, 60, 0]));
    // a note that the firmware plays
    assert!(!send(&core, &midi, [0x90, 60, 100]));
    midi.refresh(&core);
    assert!(!send(&core, &midi, [0x80, 60, 0]), "it would hang");
}

#[test]
fn a_hit_is_dropped_when_its_mapping_dies_before_the_pass() {
    for gone in 0..3 {
        let (core, mut midi) = with_action(NOTE << 4, 60);
        assert!(send(&core, &midi, [0x90, 60, 100]));
        let row = rows(&core, &mut midi)[0];
        match gone {
            0 => midi.delete(&core, &row).unwrap(),
            1 => {
                let other = Mapping {
                    number: 61,
                    ..row.mapping
                };
                midi.change(&core, &row, &other).unwrap();
                midi.refresh(&core);
            }
            _ => reload(&core, &mut midi),
        }
        pass(&core, &mut midi);
        assert_eq!(core.fired(), [], "{gone}");
    }
}

/// An action may call the service, so the pass of the owner runs none: the file runs them when the owner is free.
#[test]
fn the_tick_of_the_owner_runs_no_action() {
    let (core, mut midi) = with_action(NOTE << 4, 60);
    assert!(send(&core, &midi, [0x90, 60, 100]));
    midi.tick(&core, tick_phase::EARLY);
    assert_eq!(core.fired(), []);
}

#[test]
fn a_source_that_cannot_be_used_is_refused_for_the_source() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    for (source, number) in [(CC << 4, 98), (CC << 4, 128), (NRPN << 4, 127)] {
        let m = Mapping {
            source,
            number,
            ..mapping(STOCK, 0)
        };
        assert_eq!(midi.add(&core, &m), Err(E_CONTRACT), "{number}");
    }
}

#[test]
fn the_same_note_on_two_channels_is_two_sources() {
    let (core, mut midi) = with_action(NOTE << 4, 60);
    midi.add(&core, &action_of(NOTE << 4 | 1, 60)).unwrap();
    midi.refresh(&core);
    assert!(send(&core, &midi, [0x90, 60, 100]));
    assert!(!send(&core, &midi, [0x81, 60, 0]), "not held on channel 2");
    assert!(send(&core, &midi, [0x91, 60, 100]));
    assert!(send(&core, &midi, [0x80, 60, 0]));
    assert!(send(&core, &midi, [0x81, 60, 0]));
}

#[test]
fn a_control_runs_its_action_when_it_goes_up() {
    let (core, mut midi) = with_action(CC << 4, 80);
    let mut runs = |values: &[u8]| {
        for &value in values {
            assert!(send(&core, &midi, [0xb0, 80, value]));
        }
        pass(&core, &mut midi);
        core.fired().len() / 2
    };
    assert_eq!(runs(&[0, 63]), 0);
    assert_eq!(runs(&[64]), 1);
    assert_eq!(runs(&[127]), 1, "still up");
    assert_eq!(runs(&[0, 127]), 2);
}

#[test]
fn a_note_sets_no_knob() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    let m = Mapping {
        source: NOTE << 4,
        ..mapping(STOCK, 0)
    };
    assert_eq!(midi.add(&core, &m), Err(E_CONTRACT));
}

#[test]
fn an_nrpn_sets_the_knob_with_its_fine_data_and_in_its_range() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    let m = Mapping {
        number: 1 << 7 | 20,
        source: NRPN << 4,
        ..mapping(STOCK, 0)
    };
    midi.add(&core, &m).unwrap();
    midi.refresh(&core);
    let sources = Sources::new();
    let set = |message| {
        let receiver = Receiver {
            sources: &sources,
            word: midi.host.word,
            mappings: midi.host.mappings,
            calls: midi.host.calls,
        };
        let taken = receiver.receive(message, &midi.host, limits(core.device_id()));
        taken.then(|| midi.host.received.borrow().last().unwrap().2)
    };
    assert_eq!((set([0xb0, 99, 1]), set([0xb0, 98, 20])), (None, None));
    assert_eq!(set([0xb0, 6, 64]), Some(64 << 8));
    assert_eq!(set([0xb0, 38, 64]), Some((64 << 8) + 128));
    set([0xb0, 6, 127]);
    assert_eq!(set([0xb0, 38, 127]), Some(127 << 8), "the top of the range");
    // another number: the data goes to the firmware
    set([0xb0, 98, 21]);
    assert_eq!(set([0xb0, 6, 1]), None);
}

#[test]
fn the_actions_of_the_core_are_listed_from_any_of_them_on() {
    let core = core(profiles::DT2.id);
    let rows: Vec<_> = (0..3)
        .map(|item| {
            let mut row = dkrt_abi::binding::ActionRow::EMPTY;
            row.target = TargetId::new(7, item);
            row.label[0] = b'a' + item as u8;
            row
        })
        .collect();
    core.set_actions(&rows);
    let none = Action {
        target: TargetId::new(0, 0),
        label: [0; 24],
        module: [0; 32],
    };
    let mut out = [none; 4];
    assert_eq!(actions(&core, &FakeFirmware::default(), 1, &mut out), Ok(2));
    assert_eq!(
        (out[0].target, out[1].target.item.0, out[1].label[0]),
        (TargetId::new(7, 1), 2, b'c')
    );
    assert_eq!(
        actions(&core, &FakeFirmware::default(), 0, &mut out[..1]),
        Ok(1)
    );
}

const SETTING: TargetId = TargetId::new(7, 9);

/// `SETTING` is a setting of the module that has the action `ACT`.
fn load_setting(core: &FakeCore, midi: &Midi<FakeFirmware>) {
    load_action(core);
    midi.host.parameters.borrow_mut().push(SETTING);
    midi.host.settings.borrow_mut().push(SETTING);
}

#[test]
fn a_control_moves_a_setting_in_the_ui_task_by_the_latest_value() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    load_setting(&core, &midi);
    let mapping = Mapping {
        number: 20,
        source: CC << 4,
        target: MODULE << 5,
        to: 127,
        param: SETTING,
        ..Mapping::NONE
    };
    midi.add(&core, &mapping).unwrap();
    midi.refresh(&core);
    assert_eq!(states(&core, &mut midi), [(0, WORKS)]);
    assert!(send(&core, &midi, [0xb0, 20, 5]));
    assert!(send(&core, &midi, [0xb0, 20, 127]));
    let mut set = Vec::new();
    run_values(midi.host.mappings(), |p, raw| set.push((p, raw)));
    run_values(midi.host.mappings(), |p, raw| set.push((p, raw)));
    assert_eq!(set, [(SETTING, 127 << 8)]);
    // no knob of the firmware is asked for
    assert_eq!(*midi.host.received.borrow(), []);
    // a value that waits goes with the mapping
    assert!(send(&core, &midi, [0xb0, 20, 1]));
    midi.host.mappings().kill_modules();
    let mut set = Vec::new();
    run_values(midi.host.mappings(), |p, raw| set.push((p, raw)));
    assert_eq!(set, []);
}

#[test]
fn the_actions_end_with_the_settings_and_learn_of_one_waits_for_a_control_change() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    load_setting(&core, &midi);
    let none = Action {
        target: TargetId::new(0, 0),
        label: [0; 24],
        module: [0; 32],
    };
    let mut out = [none; 4];
    assert_eq!(actions(&core, &midi.host, 0, &mut out), Ok(2));
    assert_eq!((out[0].target, out[1].target), (ACT, SETTING));
    assert_eq!(&out[1].label[..5], b"Morph");
    assert_eq!(actions(&core, &midi.host, 1, &mut out), Ok(1));
    assert_eq!(out[0].target, SETTING);
    assert_eq!(actions(&core, &midi.host, 2, &mut out), Ok(0));
    midi.learn_action(&core, SETTING).unwrap();
    assert_eq!(midi.learn.state().mapping.target_kind(), MODULE);
}
