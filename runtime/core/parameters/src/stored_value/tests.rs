use super::fake::{Call, FakeFirmware};
use super::*;
use crate::write_gate::{Moment, WriteGate};
use dkrt_abi::parameter::{ParameterInfo, TrackLimits, SCOPE_TRACK};
use dkrt_abi::profiles;
use dkrt_sdk::E_MISSING;

fn admitted(track: u32) -> AdmittedTrack {
    let moment = Moment::new(true, TrackLimits::of(profiles::DT2.id), || false);
    let info = ParameterInfo {
        scope: SCOPE_TRACK,
        ..ParameterInfo::EMPTY
    };
    WriteGate::judge(&moment, &info, Track(track), None).unwrap()
}

#[test]
fn a_base_write_records_no_step_lock_and_sends_no_midi_and_a_turn_does_both() {
    let firmware = FakeFirmware::default();
    let value = StoredValue::at(&firmware, RowCode(7), admitted(2)).unwrap();
    value.write(0x4000, Write::Base);
    value.write(0x4100, Write::Turn);
    assert_eq!(
        firmware.calls(),
        [
            Call::ObjectOf(7, 2),
            Call::Set(0x1002, 7, 0x4000, 2, [0, 0, 1]),
            Call::Set(0x1002, 7, 0x4100, 2, [1, 1, 1])
        ]
    );
}

#[test]
fn a_received_value_is_recorded_as_a_step_lock_and_not_sent_back_over_midi() {
    let firmware = FakeFirmware::default();
    let value = StoredValue::at(&firmware, RowCode(7), admitted(2)).unwrap();
    value.write(0x4000, Write::Received);
    assert_eq!(
        firmware.calls(),
        [
            Call::ObjectOf(7, 2),
            Call::Set(0x1002, 7, 0x4000, 2, [1, 0, 1])
        ]
    );
}

#[test]
fn a_read_is_the_signed_halfword_of_the_object() {
    let firmware = FakeFirmware::default();
    let value = StoredValue::at(&firmware, RowCode(7), admitted(2)).unwrap();
    value.write(0xff00, Write::Base);
    assert_eq!(value.read(), -0x100);
}

#[test]
fn no_object_is_not_found_and_nothing_is_called_on_it() {
    let firmware = FakeFirmware::without_objects();
    let found = StoredValue::at(&firmware, RowCode(7), admitted(2)).map(|_| ());
    assert_eq!(found, Err(E_NOT_FOUND));
    assert_eq!(firmware.calls(), [Call::ObjectOf(7, 2)]);
}

#[test]
fn a_device_without_the_functions_answers_not_available_and_calls_none() {
    let firmware = FakeFirmware::without_functions();
    let found = StoredValue::at(&firmware, RowCode(7), admitted(2)).map(|_| ());
    assert_eq!(found, Err(E_MISSING));
    assert_eq!(firmware.calls(), []);
}
