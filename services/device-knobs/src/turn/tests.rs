use super::*;
use crate::fake::FakeHost;
use dkrt_abi::profiles;

#[test]
fn recording_takes_a_turn_before_a_held_trig_does() {
    for profile in &profiles::ALL {
        let host = FakeHost::new();
        assert_eq!(Turn::now(&host, profile.id), Turn::Sound);
        host.held.set(profile.key_code(TRIG16));
        // outside grid recording the sound takes the turn also with a TRIG held
        assert_eq!(Turn::now(&host, profile.id), Turn::Sound);
        host.grid.set(true);
        assert_eq!(Turn::now(&host, profile.id), Turn::Step);
        host.recording.set(true);
        assert_eq!(Turn::now(&host, profile.id), Turn::Recorded);
    }
}

#[test]
fn a_device_without_a_profile_has_no_trig_to_hold() {
    let host = FakeHost::new();
    host.held.set(1);
    assert_eq!(Turn::now(&host, 0xdead_beef), Turn::Sound);
}
