use super::*;
use crate::fake::FakeFirmware;
use crate::mappings::{Mapping, CC, STOCK};
use dkrt_abi::profiles;

fn turn(code: u32, track: u32, machine: u8) -> Turn {
    Turn {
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
                number: 20,
                source: CC << 4,
                target: STOCK << 5 | track,
                to: 127,
                code: 36,
                ..Mapping::NONE
            };
            let dt2 = limits(profiles::DT2.id);
            firmware
                .mappings
                .save(&core, crate::mappings::SLOTS, &m, dt2)
                .unwrap();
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
        turn(33, 0, 2),
        turn(200, 0, ANY_MACHINE),
        turn(105, 0, ANY_MACHINE),
        turn(33, 16, ANY_MACHINE),
    ] {
        assert!(!deliver(&firmware, dt2, &refused), "{refused:?}");
    }
    assert!(firmware.received.borrow().is_empty());
    firmware.machines.borrow_mut().insert(0, 2);
    assert!(deliver(&firmware, dt2, &turn(33, 0, 2)));
    assert!(deliver(&firmware, dt2, &turn(105, 16, ANY_MACHINE)));
    assert_eq!(
        *firmware.received.borrow(),
        [(Set::Sound, 33, 0x4000, 0), (Set::Fx, 105, 0x4000, 16)]
    );
}
