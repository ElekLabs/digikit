use super::*;
use dkrt_abi::profiles::{DN2, DT2, ST};
use dkrt_test_support::FakeCore;

#[test]
fn the_tracks_end_at_16_and_on_the_syntakt_at_the_8_digital_tracks() {
    for (p, tracks) in [(DT2, 16), (DN2, 16), (ST, 8)] {
        let core = FakeCore::on_device(p.id);
        assert!(holds(&core, tracks - 1), "{}", p.id);
        assert!(!holds(&core, tracks), "{}", p.id);
    }
}

#[test]
fn a_device_without_an_entry_holds_none() {
    assert!(!holds(&FakeCore::on_device(0), 0));
}
