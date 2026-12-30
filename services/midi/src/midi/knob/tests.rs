use super::*;
use crate::fake::FakeFirmware;
use crate::midi::calls::stock_names;
use crate::stock_call::limits;
use dkrt_abi::binding::TargetId;
use dkrt_abi::profiles;
use dkrt_sdk::E_CONTRACT;
use dkrt_test_support::FakeCore;

/// A module knob's parameter, at code 300 on track 0.
const MODULE_KNOB: TargetId = TargetId::new(10, 20);

fn setup(device: u32) -> (FakeCore, Midi<FakeFirmware>, &'static TrackLimits) {
    let mut core = FakeCore::new();
    core.device = device;
    let midi = Midi::new(FakeFirmware::default());
    midi.host.knob(36, 7);
    midi.host.codes.borrow_mut()[0] = 36;
    (core, midi, limits(device).expect("limits"))
}

#[test]
fn a_stock_knob_is_its_code_on_the_track_of_the_page_over_the_whole_range() {
    let (core, midi, limits) = setup(profiles::DT2.id);
    midi.host.track.set(3);
    let m = midi.knob(&core, limits, 0).expect("knob");
    assert_eq!((m.target_kind(), m.track(), m.code), (STOCK, 3, 36));
    assert_eq!((m.from, m.to), (0, 127));
    assert!(m.valid(limits));
}

#[test]
fn a_code_of_the_fx_set_takes_the_fx_track_not_the_selected_one() {
    let (core, midi, limits) = setup(profiles::DT2.id);
    midi.host.sets.borrow_mut().insert(36, Set::Fx);
    midi.host.track.set(2);
    let m = midi.knob(&core, limits, 0).expect("knob");
    assert_eq!(Some(m.track()), limits.fx_track);
}

#[test]
fn a_track_that_may_not_be_set_is_refused_before_the_page_or_the_firmware_is_asked() {
    let (core, midi, limits) = setup(profiles::ST.id);
    midi.host.track.set(9);
    assert_eq!(midi.knob(&core, limits, 0), Err(E_RANGE));
    assert!(midi.host.objects.borrow().is_empty());
}

#[test]
fn a_module_knob_is_the_parameter_that_has_its_code() {
    let (core, midi, limits) = setup(profiles::DT2.id);
    midi.host.codes.borrow_mut()[1] = 300;
    midi.host.sets.borrow_mut().insert(300, Set::Sound);
    midi.host
        .parameters
        .borrow_mut()
        .extend([TargetId::new(1, 1), MODULE_KNOB]);
    core.parameter_codes.borrow_mut().insert((10, 20, 0), 300);
    let m = midi.knob(&core, limits, 1).expect("knob");
    assert_eq!((m.target_kind(), m.code, m.param), (MODULE, 0, MODULE_KNOB));
}

#[test]
fn what_cannot_be_mapped_says_why() {
    let (core, midi, limits) = setup(profiles::DT2.id);
    midi.host.page_open.set(false);
    assert_eq!(midi.knob(&core, limits, 0), Err(E_STATE));
    midi.host.page_open.set(true);
    assert_eq!(midi.knob(&core, limits, 1), Err(E_NOT_FOUND), "no knob");
    // a Trig or MIDI knob has no set
    midi.host.codes.borrow_mut()[1] = 5;
    assert_eq!(midi.knob(&core, limits, 1), Err(E_UNMAPPABLE));
    // a knob with no stock row and no module parameter
    midi.host.sets.borrow_mut().insert(331, Set::Sound);
    midi.host.codes.borrow_mut()[2] = 331;
    assert_eq!(midi.knob(&core, limits, 2), Err(E_UNMAPPABLE));
}

#[test]
fn only_a_stock_knob_that_is_still_the_same_has_names() {
    let (core, midi, limits) = setup(profiles::DT2.id);
    let mut m = midi.knob(&core, limits, 0).expect("knob");
    assert!(stock_names(&midi.host, &core, &m).is_ok());
    m.param = TargetId::new(1, 0);
    assert_eq!(stock_names(&midi.host, &core, &m), Err(E_UNMAPPABLE));
    m.target = MODULE << 5;
    assert_eq!(stock_names(&midi.host, &core, &m), Err(E_CONTRACT));
}
