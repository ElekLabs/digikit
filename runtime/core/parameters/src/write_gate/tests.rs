use super::*;
use dkrt_abi::profiles;

fn info(scope: u8) -> ParameterInfo {
    ParameterInfo {
        scope,
        ..ParameterInfo::EMPTY
    }
}

/// The tracks `0 .. 64` and two far ones that a write of `scope` reaches the firmware with, as (caller's track, firmware's track).
fn admitted(device: u32, scope: u8) -> Vec<(u32, u32)> {
    let moment = Moment::new(true, TrackLimits::of(device), || false);
    (0..64)
        .chain([0x8000_0000, u32::MAX])
        .filter_map(|t| {
            WriteGate::judge(&moment, &info(scope), Track(t), Some(Write::Turn))
                .ok()
                .map(|a| (t, a.track().0))
        })
        .collect()
}

fn same(tracks: core::ops::Range<u32>) -> Vec<(u32, u32)> {
    tracks.map(|t| (t, t)).collect()
}

fn on_the_fx_track(callers: core::ops::RangeInclusive<u32>) -> Vec<(u32, u32)> {
    callers.map(|t| (t, 16)).collect()
}

// The firmware checks no track. On each device file these are all the tracks that get through.

#[test]
fn the_syntakt_writes_only_its_digital_tracks_and_no_effect_value() {
    // tracks 9 to 12 are analog and 13 is the FX track: indices 8 to 12
    assert_eq!(admitted(profiles::ST.id, SCOPE_TRACK), same(0..8));
    assert_eq!(admitted(profiles::ST.id, SCOPE_KIT), []);
}

#[test]
fn the_digitakt_writes_its_sixteen_tracks_and_effects_on_the_fx_track() {
    assert_eq!(admitted(profiles::DT2.id, SCOPE_TRACK), same(0..16));
    assert_eq!(
        admitted(profiles::DT2.id, SCOPE_KIT),
        on_the_fx_track(0..=16)
    );
}

#[test]
fn the_digitone_writes_its_sixteen_tracks_and_effects_on_the_fx_track() {
    assert_eq!(admitted(profiles::DN2.id, SCOPE_TRACK), same(0..16));
    assert_eq!(
        admitted(profiles::DN2.id, SCOPE_KIT),
        on_the_fx_track(0..=16)
    );
}

#[test]
fn every_device_file_has_limits_and_an_unknown_device_has_no_track() {
    for p in profiles::ALL {
        assert!(TrackLimits::of(p.id).is_some(), "device {}", p.id);
    }
    assert_eq!(admitted(99, SCOPE_TRACK), []);
    assert_eq!(admitted(99, SCOPE_KIT), []);
}

#[test]
fn each_rule_gives_its_own_answer_and_the_first_broken_one_wins() {
    let limits = TrackLimits::of(profiles::DT2.id);
    let answer = |ui_task, held: bool, scope, track| {
        WriteGate::judge(
            &Moment::new(ui_task, limits, move || held),
            &info(scope),
            Track(track),
            Some(Write::Turn),
        )
        .map(|a| a.track().0)
    };
    assert_eq!(answer(true, false, SCOPE_TRACK, 3), Ok(3));
    assert_eq!(answer(false, true, SCOPE_TRACK, 99), Err(E_CONTEXT));
    assert_eq!(answer(true, true, SCOPE_TRACK, 99), Err(E_RANGE));
    assert_eq!(answer(true, true, SCOPE_TRACK, 3), Err(E_HELD));
    assert_eq!(answer(true, false, 0, 3), Err(E_CONTRACT));
}

#[test]
fn the_keys_are_asked_only_for_a_turn_that_passed_the_other_rules() {
    let asked = core::cell::Cell::new(0);
    let moment = Moment::new(true, TrackLimits::of(profiles::ST.id), || {
        asked.set(asked.get() + 1);
        false
    });
    assert!(WriteGate::judge(&moment, &info(SCOPE_TRACK), Track(8), Some(Write::Turn)).is_err());
    assert!(WriteGate::judge(&moment, &info(SCOPE_KIT), Track(0), Some(Write::Turn)).is_err());
    assert!(WriteGate::judge(&moment, &info(SCOPE_TRACK), Track(0), Some(Write::Base)).is_ok());
    assert_eq!(asked.get(), 0);
    assert!(WriteGate::judge(&moment, &info(SCOPE_TRACK), Track(0), Some(Write::Turn)).is_ok());
    assert_eq!(asked.get(), 1);
}
