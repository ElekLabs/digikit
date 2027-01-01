use super::*;
use crate::declarations::fake::{Module, Tables, EFFECT, MACHINE};
use crate::device::Device;
use crate::stored_value::fake::{Call, FakeFirmware};
use crate::stored_value::Write;
use crate::stores::fixture::{
    stores, with, with_old_knobs, Made, DESCRIBED, OTHER_MACHINE, ROW_DEF,
};
use dkrt_abi::parameter::{ParameterRange, TrackLimits};
use dkrt_abi::profiles;
use dkrt_sdk::{E_CONTEXT, E_HELD, E_NOT_FOUND, E_RANGE};

const KNOB: TargetId = TargetId::new(1, 2);
const EFFECT_KNOB: TargetId = TargetId::new(9, 9);

/// Two machine knobs of module 1 and an effect knob of module 9.
const TABLES: Tables = Tables(&[
    Module {
        owner: 1,
        id: 1,
        entries: &[(MACHINE, 0, 2), (MACHINE, 0, 3)],
    },
    Module {
        owner: 9,
        id: 9,
        entries: &[(EFFECT, 0, 9)],
    },
]);
const KNOBS: Made = Made {
    owner: 1,
    unit_kind: MACHINE,
    first: 100,
};
const EFFECTS: Made = Made {
    owner: 9,
    unit_kind: EFFECT,
    first: 200,
};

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
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS, EFFECTS]));
    for p in profiles::ALL {
        let firmware = FakeFirmware::default();
        let set = |moment: &Moment<_>, id, track| {
            parameters.set(
                &Device::new(&TABLES, &stores, &firmware),
                moment,
                id,
                Track(track),
                1,
                Write::Base,
            )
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
        assert_eq!(set(&moment(99, true, false), KNOB, 0), Err(E_RANGE));
        assert_eq!(firmware.calls(), [], "device {}", p.id);
    }
    let screen = Drawn::default();
    parameters.flush(&screen);
    assert_eq!(screen.0.get(), 0);
}

#[test]
fn the_syntakts_analog_and_fx_tracks_are_never_read_or_written() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS, EFFECTS]));
    let firmware = FakeFirmware::default();
    let st = moment(profiles::ST.id, true, false);
    for track in 8..=12 {
        for id in [KNOB, EFFECT_KNOB] {
            let got = parameters.get(
                &Device::new(&TABLES, &stores, &firmware),
                &st,
                id,
                Track(track),
            );
            assert_eq!(got, Err(E_RANGE));
            let set = parameters.set(
                &Device::new(&TABLES, &stores, &firmware),
                &st,
                id,
                Track(track),
                1,
                Write::Base,
            );
            assert_eq!(set, Err(E_RANGE));
        }
    }
    assert_eq!(firmware.calls(), []);
}

#[test]
fn what_is_set_is_read_back_on_its_track_and_the_page_is_drawn_once() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS]));
    let firmware = FakeFirmware::default();
    let set = |track, value| {
        parameters.set(
            &Device::new(&TABLES, &stores, &firmware),
            &here(),
            KNOB,
            Track(track),
            value,
            Write::Base,
        )
    };
    let get = |track| {
        parameters.get(
            &Device::new(&TABLES, &stores, &firmware),
            &here(),
            KNOB,
            Track(track),
        )
    };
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
    let (parameters, stores) = (Parameters::new(), stores(&[EFFECTS]));
    let firmware = FakeFirmware::default();
    let set = parameters.set(
        &Device::new(&TABLES, &stores, &firmware),
        &here(),
        EFFECT_KNOB,
        Track(3),
        0x100,
        Write::Base,
    );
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
    let got = parameters.get(
        &Device::new(&TABLES, &stores, &FakeFirmware::default()),
        &held,
        KNOB,
        Track(0),
    );
    assert_eq!(got, Ok(0));
}

#[test]
fn while_a_mode_key_is_held_a_set_and_a_received_value_land_and_a_turn_is_refused() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS]));
    let held = moment(profiles::DT2.id, true, true);
    let firmware = FakeFirmware::default();
    let write = |write| {
        parameters.set(
            &Device::new(&TABLES, &stores, &firmware),
            &held,
            KNOB,
            Track(2),
            0x100,
            write,
        )
    };
    assert_eq!(write(Write::Turn), Err(E_HELD));
    assert_eq!(firmware.calls(), []);
    assert_eq!(write(Write::Base), Ok(()));
    assert_eq!(
        firmware.calls(),
        [
            Call::ObjectOf(100, 2),
            Call::Set(0x1002, 100, 0x100, 2, [0, 0, 1])
        ]
    );
    assert_eq!(write(Write::Received), Ok(()));
    assert_eq!(
        firmware.calls().last(),
        Some(&Call::Set(0x1002, 100, 0x100, 2, [1, 0, 1]))
    );
}

#[test]
fn a_parameter_is_found_by_the_ids_of_its_module_and_itself() {
    let tables = Tables(Box::leak(Box::new([Module {
        owner: 1,
        id: dkheader::name_hash("made/module"),
        entries: Box::leak(Box::new([(MACHINE, 0, dkheader::name_hash("decay"))])),
    }])));
    let parameters = Parameters::new();
    let find = |id: &[u8]| parameters.find(&tables, &here(), b"made/module", id);
    let decay = TargetId::new(
        dkheader::name_hash("made/module"),
        dkheader::name_hash("decay"),
    );
    assert_eq!(find(b"decay"), Ok(decay));
    assert_eq!(find(b"attack"), Err(E_NOT_FOUND));
}

#[test]
fn next_lists_every_declared_parameter_once() {
    let (parameters, stores) = (Parameters::new(), stores(&[]));
    let mut listed = vec![];
    let mut at = START;
    while let Ok(id) = parameters.next(&TABLES, &stores, &here(), at) {
        listed.push(id);
        at = id;
    }
    assert_eq!(listed, [KNOB, TargetId::new(1, 3), EFFECT_KNOB]);
    let gone = parameters.next(&TABLES, &stores, &here(), TargetId::new(7, 7));
    assert_eq!(gone, Err(E_NOT_FOUND));
}

/// A file from elsewhere may name two knobs of a module alike; the packer refuses it.
#[test]
fn next_ends_when_two_knobs_of_a_module_have_one_name() {
    const TWICE: Tables = Tables(&[Module {
        owner: 1,
        id: 1,
        entries: &[
            (MACHINE, 0, 2),
            (MACHINE, 0, 3),
            (MACHINE, 1, 2),
            (MACHINE, 1, 4),
        ],
    }]);
    let (parameters, stores) = (Parameters::new(), stores(&[]));
    let mut listed = vec![];
    let mut at = START;
    while let Ok(id) = parameters.next(&TWICE, &stores, &here(), at) {
        assert!(listed.len() < 8, "the list does not end: {listed:?}");
        listed.push(id);
        at = id;
    }
    // what stands between the two is left out; no name comes twice
    assert_eq!(listed, [TargetId::new(1, 2), TargetId::new(1, 4)]);
}

#[test]
fn info_is_the_declaration_with_what_the_row_holds() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS]));
    let mut info = ParameterInfo::EMPTY;
    let told = parameters.info(
        &Device::new(&TABLES, &stores, &FakeFirmware::default()),
        &here(),
        KNOB,
        &mut info,
    );
    assert_eq!(told, Ok(()));
    let row = ParameterRange {
        min: 0,
        max: 0x7f00,
        def: ROW_DEF,
    };
    assert_eq!(info.range, row);
    // declared, and held by no running service: nothing is told of it
    let untaken = parameters.info(
        &Device::new(&TABLES, &stores, &FakeFirmware::default()),
        &here(),
        EFFECT_KNOB,
        &mut info,
    );
    assert_eq!(untaken, Err(E_NOT_FOUND));
    assert_eq!(info.range, row);
}

#[test]
fn every_call_is_refused_off_the_ui_task() {
    let (parameters, stores) = (Parameters::new(), stores(&[KNOBS]));
    let off = moment(profiles::DT2.id, false, false);
    let firmware = FakeFirmware::default();
    assert_eq!(parameters.find(&TABLES, &off, b"a", b"b"), Err(E_CONTEXT));
    assert_eq!(
        parameters.next(&TABLES, &stores, &off, START),
        Err(E_CONTEXT)
    );
    let mut info = ParameterInfo::EMPTY;
    let told = parameters.info(
        &Device::new(&TABLES, &stores, &FakeFirmware::default()),
        &off,
        KNOB,
        &mut info,
    );
    assert_eq!(told, Err(E_CONTEXT));
    assert_eq!(info, ParameterInfo::EMPTY);
    let got = parameters.get(
        &Device::new(&TABLES, &stores, &firmware),
        &off,
        KNOB,
        Track(0),
    );
    assert_eq!(got, Err(E_CONTEXT));
    assert_eq!(firmware.calls(), []);
}

#[test]
fn a_device_knob_is_read_and_set_by_the_row_that_its_store_names() {
    let parameters = Parameters::new();
    let stores = with(&[KNOBS], true);
    let firmware = FakeFirmware::default();
    let device = Device::new(&TABLES, &stores, &firmware);
    let knob = TargetId::device(3);
    parameters
        .set(&device, &here(), knob, Track(0), 640, Write::Base)
        .unwrap();
    assert_eq!(parameters.get(&device, &here(), knob, Track(0)), Ok(640));
    assert_eq!(
        parameters.get(&device, &here(), knob, Track(OTHER_MACHINE)),
        Err(E_NOT_FOUND)
    );
    assert_eq!(
        parameters.get(&device, &here(), TargetId::device(4), Track(0)),
        Err(E_NOT_FOUND)
    );
    // a value is read and written by the row's number: no facts are asked for
    assert_eq!(DESCRIBED.get(), 0);
}

#[test]
fn a_device_knob_of_a_service_without_the_number_call_is_read_and_set_as_before() {
    let parameters = Parameters::new();
    let stores = with_old_knobs(&[KNOBS]);
    let firmware = FakeFirmware::default();
    let device = Device::new(&TABLES, &stores, &firmware);
    let knob = TargetId::device(3);
    parameters
        .set(&device, &here(), knob, Track(0), 640, Write::Base)
        .unwrap();
    assert_eq!(parameters.get(&device, &here(), knob, Track(0)), Ok(640));
    assert_eq!(
        parameters.get(&device, &here(), knob, Track(OTHER_MACHINE)),
        Err(E_NOT_FOUND)
    );
    assert!(DESCRIBED.get() > 0);
}

#[test]
fn the_list_of_the_modules_is_the_same_with_the_knobs_service_and_without() {
    let parameters = Parameters::new();
    let list = |stores: &Stores, mut at: TargetId| {
        let mut all = vec![];
        while let Ok(id) = parameters.next(&TABLES, stores, &here(), at) {
            all.push(id);
            at = id;
        }
        all
    };
    let (without, with_knobs) = (with(&[KNOBS], false), with(&[KNOBS], true));
    assert_eq!(list(&with_knobs, START), list(&without, START));
    assert_eq!(
        list(&with_knobs, TargetId::device(3)),
        [TargetId::device(8)]
    );
    assert_eq!(list(&without, TargetId::device(3)), []);
}

/// A setting of module 3 in word 1.
const WORD_TABLES: Tables = Tables(&[Module {
    owner: 3,
    id: 3,
    entries: &[(crate::declarations::fake::SETTING, 1, 4)],
}]);

#[test]
fn a_setting_is_read_and_set_in_its_word_with_no_firmware_call_and_no_track() {
    let (parameters, stores) = (Parameters::new(), stores(&[]));
    let firmware = FakeFirmware::default();
    let device = Device::new(&WORD_TABLES, &stores, &firmware);
    let id = TargetId::new(3, 4);
    // any track, also an analog one of the Syntakt
    let syntakt = moment(profiles::ST.id, true, false);
    for (value, held) in [(0x100, 0x100), (-5, 0), (0x9000, 0x7f00)] {
        assert_eq!(
            parameters.set(&device, &syntakt, id, Track(11), value, Write::Received),
            Ok(())
        );
        assert_eq!(parameters.get(&device, &syntakt, id, Track(0)), Ok(held));
    }
    let held = moment(profiles::DT2.id, true, true);
    assert_eq!(
        parameters.set(&device, &held, id, Track(0), 1, Write::Turn),
        Err(E_HELD)
    );
    let elsewhere = moment(profiles::DT2.id, false, false);
    assert_eq!(
        parameters.set(&device, &elsewhere, id, Track(0), 1, Write::Base),
        Err(E_CONTEXT)
    );
    assert_eq!(parameters.get(&device, &held, id, Track(0)), Ok(0x7f00));
    assert_eq!(firmware.calls(), []);
}

#[test]
fn a_setting_is_listed_and_told_of_from_its_declaration_alone() {
    let (parameters, stores) = (Parameters::new(), stores(&[]));
    let firmware = FakeFirmware::default();
    let next = parameters.next(&WORD_TABLES, &stores, &here(), TargetId::new(0, 0));
    assert_eq!(next, Ok(TargetId::new(3, 4)));
    let mut info = ParameterInfo::EMPTY;
    let device = Device::new(&WORD_TABLES, &stores, &firmware);
    assert_eq!(
        parameters.info(&device, &here(), TargetId::new(3, 4), &mut info),
        Ok(())
    );
    assert_eq!((info.range.max, info.flags), (0x7f00, 0));
}
