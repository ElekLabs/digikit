use super::*;
use crate::fake::FakeFirmware;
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
