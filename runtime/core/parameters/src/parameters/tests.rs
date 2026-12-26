use super::*;
use crate::stored_value::fake::{Call, FakeFirmware};
use crate::stores::fixture::{stores, EFFECT, KNOBS, OTHER_MACHINE};
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::profiles;
use dkrt_sdk::{E_CONTEXT, E_HELD, E_RANGE};

const KNOB: TargetId = TargetId::new(1, 2);
const EFFECT_KNOB: TargetId = TargetId::new(9, 9);

fn moment(device: u32, ui_task: bool, held: bool) -> Moment<impl Fn() -> bool> {
    Moment::new(ui_task, TrackLimits::of(device), move || held)
}

fn here() -> Moment<impl Fn() -> bool> {
    moment(profiles::DT2.id, true, false)
}

#[derive(Default)]
struct Drawn(core::cell::Cell<u32>);

impl Screen for Drawn {
    fn redraw(&self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn a_refused_set_makes_no_firmware_call_at_all_on_any_device() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS, EFFECT]));
    for p in profiles::ALL {
        let firmware = FakeFirmware::default();
        let set = |moment: &Moment<_>, id, track| {
            parameters.set(&stores, &firmware, moment, id, Track(track), 1)
        };
        let ok = moment(p.id, true, false);
        for track in p.tracks..p.tracks + 8 {
            // the FX track of a device that has one is no track with a sound
            assert_eq!(set(&ok, KNOB, track), Err(E_RANGE), "{} {track}", p.id);
        }
        assert_eq!(set(&ok, KNOB, u32::MAX), Err(E_RANGE));
        assert_eq!(set(&ok, KNOB, OTHER_MACHINE), Err(E_NOT_FOUND));
        assert_eq!(set(&ok, TargetId::new(1, 9), 0), Err(E_NOT_FOUND));
        assert_eq!(set(&moment(p.id, false, false), KNOB, 0), Err(E_CONTEXT));
        assert_eq!(set(&moment(p.id, true, true), KNOB, 0), Err(E_HELD));
        assert_eq!(set(&moment(99, true, false), KNOB, 0), Err(E_RANGE));
        assert_eq!(firmware.calls(), [], "device {}", p.id);
    }
    let screen = Drawn::default();
    parameters.flush(&screen);
    assert_eq!(screen.0.get(), 0);
}

#[test]
fn the_syntakts_analog_and_fx_tracks_are_never_read_or_written() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS, EFFECT]));
    let firmware = FakeFirmware::default();
    let st = moment(profiles::ST.id, true, false);
    for track in 8..=12 {
        for id in [KNOB, EFFECT_KNOB] {
            let got = parameters.get(&stores, &firmware, &st, id, Track(track));
            assert_eq!(got, Err(E_RANGE));
            let set = parameters.set(&stores, &firmware, &st, id, Track(track), 1);
            assert_eq!(set, Err(E_RANGE));
        }
    }
    assert_eq!(firmware.calls(), []);
}

#[test]
fn what_is_set_is_read_back_on_its_track_and_the_page_is_drawn_once() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS]));
    let firmware = FakeFirmware::default();
    let set = |track, value| parameters.set(&stores, &firmware, &here(), KNOB, Track(track), value);
    let get = |track| parameters.get(&stores, &firmware, &here(), KNOB, Track(track));
    assert_eq!(set(2, 0x100), Ok(()));
    assert_eq!(set(3, 0x200), Ok(()));
    assert_eq!((get(2), get(3)), (Ok(0x100), Ok(0x200)));
    let screen = Drawn::default();
    parameters.flush(&screen);
    parameters.flush(&screen);
    assert_eq!(screen.0.get(), 1);
}

#[test]
fn a_kit_value_goes_to_the_fx_track_whatever_track_the_caller_names() {
    let (parameters, stores) = (Parameters::new(), stores(&[EFFECT]));
    let firmware = FakeFirmware::default();
    let set = parameters.set(&stores, &firmware, &here(), EFFECT_KNOB, Track(3), 0x100);
    assert_eq!(set, Ok(()));
    assert_eq!(
        firmware.calls(),
        [
            Call::ObjectOf(200, 16),
            Call::Set(0x1010, 200, 0x100, 16, [0, 0, 1])
        ]
    );
}

#[test]
fn a_read_is_allowed_while_a_mode_key_is_held() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS]));
    let held = moment(profiles::DT2.id, true, true);
    let got = parameters.get(&stores, &FakeFirmware::default(), &held, KNOB, Track(0));
    assert_eq!(got, Ok(0));
}

#[test]
fn a_parameter_is_found_by_the_ids_of_its_module_and_itself() {
    let hashes: &'static [(u32, u32, u32, u8)] = Box::leak(Box::new([(
        dkheader::name_hash("made/module"),
        dkheader::name_hash("decay"),
        1,
        dkrt_abi::parameter::SCOPE_TRACK,
    )]));
    let (parameters, stores) = (Parameters::new(), stores(&[hashes]));
    let find = |id: &[u8]| parameters.find(&stores, &here(), b"made/module", id);
    assert_eq!(find(b"decay"), Ok(TargetId::new(hashes[0].0, hashes[0].1)));
    assert_eq!(find(b"attack"), Err(E_NOT_FOUND));
}

#[test]
fn next_lists_every_parameter_of_every_service_once() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS, EFFECT]));
    let mut listed = vec![];
    let mut at = START;
    while let Ok(id) = parameters.next(&stores, &here(), at) {
        listed.push(id);
        at = id;
    }
    assert_eq!(listed, [KNOB, TargetId::new(1, 3), EFFECT_KNOB]);
    let gone = parameters.next(&stores, &here(), TargetId::new(7, 7));
    assert_eq!(gone, Err(E_NOT_FOUND));
}

#[test]
fn every_call_is_refused_off_the_ui_task() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS]));
    let off = moment(profiles::DT2.id, false, false);
    let firmware = FakeFirmware::default();
    assert_eq!(parameters.find(&stores, &off, b"a", b"b"), Err(E_CONTEXT));
    assert_eq!(parameters.next(&stores, &off, START), Err(E_CONTEXT));
    let mut info = ParameterInfo::EMPTY;
    let told = parameters.info(&stores, &off, KNOB, &mut info);
    assert_eq!(told, Err(E_CONTEXT));
    assert_eq!(info, ParameterInfo::EMPTY);
    let got = parameters.get(&stores, &firmware, &off, KNOB, Track(0));
    assert_eq!(got, Err(E_CONTEXT));
    assert_eq!(firmware.calls(), []);
}
