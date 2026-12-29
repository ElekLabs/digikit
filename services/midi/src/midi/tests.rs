use super::*;
use crate::fake::FakeFirmware;
use crate::mappings::{Mapping, MODULE, STOCK};
use crate::route::route;
use crate::stock_call::Set;
use dkrt_abi::binding::TargetId;
use dkrt_abi::profiles;
use dkrt_sdk::{E_RANGE, E_UNMAPPABLE};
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

/// The live job runs, or is done; each call of `job(_, true)` is a new one.
fn job(core: &FakeCore, runs: bool) {
    if runs {
        core.live_serial.set(core.live_serial.get() + 1);
    }
    core.live_job.set([if runs { 1 } else { 2 }, 0, 0, 0, 0]);
}

fn mapping(target: u8, track: u8) -> Mapping {
    Mapping {
        channel: 0,
        cc: 20,
        track,
        target,
        from: 0,
        to: 127,
        code: 36,
        param: KNOB,
    }
}

fn actions(midi: &Midi<FakeFirmware>) -> Vec<(u32, u8)> {
    let mappings = midi.host.mappings;
    let mut from = 0;
    std::iter::from_fn(|| {
        let (slot, a) = route(mappings, from, [0xb0, 20, 1])?;
        from = slot + 1;
        Some((a.code, a.machine))
    })
    .collect()
}

fn codes(midi: &Midi<FakeFirmware>) -> Vec<u32> {
    actions(midi).iter().map(|&(code, _)| code).collect()
}

#[test]
fn a_saved_stock_knob_is_live_after_the_tick() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    assert_eq!(midi.save(&core, &mapping(STOCK, 0)), Ok(0));
    assert_eq!(codes(&midi), NONE);
    midi.refresh(&core);
    assert_eq!(codes(&midi), [36]);
    assert_eq!(midi.delete(&core, 0), Ok(()));
    assert_eq!(codes(&midi), NONE);
}

#[test]
fn a_saved_knob_whose_row_changed_stays_dead_and_listed() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.save(&core, &mapping(STOCK, 0)).unwrap();
    midi.host.knob(36, 8);
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE);
    let mut out = [mapping(0, 0); 2];
    assert_eq!(midi.list(&core, 0, &mut out), Ok(2));
    assert_eq!((out[0].code, out[0].target, out[1].target), (36, STOCK, 0));
}

#[test]
fn a_module_knob_is_dead_from_the_question_to_detach_until_the_job_is_over() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    core.parameter_codes.borrow_mut().insert(ON_TRACK_0, 300);
    core.track_types.borrow_mut().insert(0, 16);
    midi.host.sets.borrow_mut().insert(300, Set::Sound);
    midi.save(&core, &mapping(MODULE, 0)).unwrap();
    midi.refresh(&core);
    assert_eq!(codes(&midi), [300]);
    job(&core, true);
    assert_eq!(Provider::<FakeCore>::can_detach(&midi, &core), Ok(()));
    assert_eq!(codes(&midi), NONE, "before the module's rows go");
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE);
    core.parameter_codes.borrow_mut().clear();
    job(&core, false);
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE);
    // the module again, with another code
    job(&core, true);
    core.parameter_codes.borrow_mut().insert(ON_TRACK_0, 301);
    job(&core, false);
    midi.refresh(&core);
    assert_eq!(codes(&midi), [301]);
}

#[test]
fn a_module_knob_follows_the_machine_of_its_track() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    core.track_types.borrow_mut().insert(0, 0);
    // saved while the track has another machine
    midi.save(&core, &mapping(MODULE, 0)).unwrap();
    midi.refresh(&core);
    assert_eq!(codes(&midi), NONE);
    core.parameter_codes.borrow_mut().insert(ON_TRACK_0, 300);
    core.track_types.borrow_mut().insert(0, 16);
    // one pass sees the other machine, the next looks the code up
    midi.refresh(&core);
    midi.refresh(&core);
    assert_eq!(actions(&midi), [(300, 16)]);
}

#[test]
fn a_barred_syntakt_track_is_refused_before_any_call() {
    let (core, mut midi) = (core(profiles::ST.id), midi());
    for track in 8..=12 {
        for target in [STOCK, MODULE] {
            let refused = midi.save(&core, &mapping(target, track));
            assert_eq!(refused, Err(E_RANGE), "track {track}");
        }
    }
    assert!(midi.host.objects.borrow().is_empty());
    assert_eq!(midi.save(&core, &mapping(STOCK, 7)), Ok(0));
}

#[test]
fn a_knob_of_a_stub_set_or_no_knob_is_refused_and_nothing_is_saved() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    midi.host.sets.borrow_mut().clear();
    assert_eq!(midi.save(&core, &mapping(STOCK, 0)), Err(E_UNMAPPABLE));
    let none = Mapping {
        code: 999,
        ..mapping(STOCK, 0)
    };
    assert_eq!(midi.save(&core, &none), Err(E_UNMAPPABLE));
    assert!(core.settings.borrow().is_empty());
}

#[test]
fn a_call_in_flight_keeps_the_service_and_its_module_knobs_still_die() {
    let (core, mut midi) = (core(profiles::DT2.id), midi());
    core.parameter_codes.borrow_mut().insert(ON_TRACK_0, 300);
    midi.host.sets.borrow_mut().insert(300, Set::Sound);
    midi.save(&core, &mapping(MODULE, 0)).unwrap();
    midi.refresh(&core);
    midi.host.calls.begin();
    assert!(Provider::<FakeCore>::can_stop(&midi, &core).is_err());
    assert!(Provider::<FakeCore>::can_detach(&midi, &core).is_err());
    assert_eq!(codes(&midi), NONE);
}
