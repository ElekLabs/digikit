use super::*;
use crate::fake::FakeFirmware;
use crate::mappings::{Mapping, STOCK};
use dkrt_abi::profiles;

fn action(code: u32, track: u32, machine: u8) -> Action {
    Action {
        code,
        track,
        machine,
        raw: 0x4000,
    }
}

fn limits(device: u32) -> &'static TrackLimits {
    TrackLimits::of(device).expect("a device")
}

/// Two mappings of CC 20 on channel 0, live on tracks 0 and 1.
fn two_mappings(firmware: &FakeFirmware) {
    let core = dkrt_test_support::FakeCore::new();
    // SAFETY: one thread
    unsafe {
        firmware.mappings.load(&core).unwrap();
        for track in 0..2 {
            let m = Mapping {
                cc: 20,
                track,
                target: STOCK,
                to: 127,
                code: 36,
                ..Mapping::NONE
            };
            firmware.mappings.save(&core, &m).unwrap();
            firmware
                .mappings
                .set_live(usize::from(track), Mappings::word(36, ANY_MACHINE));
        }
    }
}

#[test]
fn the_count_is_up_in_each_call_and_down_after_the_message() {
    let firmware = FakeFirmware::default();
    firmware.knob(36, 7);
    two_mappings(&firmware);
    let calls = firmware.calls;
    let dt2 = limits(profiles::DT2.id);
    assert!(calls.run(firmware.mappings, [0xb0, 20, 64], &firmware, dt2));
    assert_eq!(*firmware.busy_in_call.borrow(), [true, true]);
    assert!(!calls.busy());
}

#[test]
fn a_message_with_no_mapping_asks_the_firmware_nothing() {
    let firmware = FakeFirmware::default();
    two_mappings(&firmware);
    let dt2 = limits(profiles::DT2.id);
    assert!(!firmware
        .calls
        .run(firmware.mappings, [0xb0, 21, 64], &firmware, dt2));
    assert!(firmware.objects.borrow().is_empty());
}

#[test]
fn another_machine_a_stub_set_or_a_track_outside_the_set_is_not_written() {
    let firmware = FakeFirmware::default();
    firmware.knob(33, 2);
    firmware.sets.borrow_mut().insert(105, Set::Fx);
    firmware.machines.borrow_mut().insert(0, 1);
    let dt2 = limits(profiles::DT2.id);
    for refused in [
        action(33, 0, 2),
        action(200, 0, ANY_MACHINE),
        action(105, 0, ANY_MACHINE),
        action(33, 16, ANY_MACHINE),
    ] {
        assert!(!deliver(&firmware, dt2, &refused), "{refused:?}");
    }
    assert!(firmware.received.borrow().is_empty());
    firmware.machines.borrow_mut().insert(0, 2);
    assert!(deliver(&firmware, dt2, &action(33, 0, 2)));
    assert!(deliver(&firmware, dt2, &action(105, 16, ANY_MACHINE)));
    assert_eq!(
        *firmware.received.borrow(),
        [(Set::Sound, 33, 0x4000, 0), (Set::Fx, 105, 0x4000, 16)]
    );
}

#[test]
fn a_call_in_flight_keeps_the_count_up() {
    let calls = StockCall::new();
    calls.begin();
    assert!(calls.busy());
    calls.end();
    assert!(!calls.busy());
}
