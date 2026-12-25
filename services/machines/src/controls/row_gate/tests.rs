use super::*;
use dkrt_abi::profiles::{DN2, DT2, ST};
use dkrt_test_support::{FakeCore, FakeFw};

#[test]
fn the_first_track_past_the_devices_count_is_refused() {
    for (p, tracks) in [(DT2, 16), (DN2, 16), (ST, 8)] {
        let core = FakeCore::on_device(p.id);
        let fw = FakeFw::default();
        assert_eq!(
            RowGate::of(&core, &fw, tracks - 1),
            RowGate::Step,
            "{}",
            p.id
        );
        assert_eq!(
            RowGate::of(&core, &fw, tracks),
            RowGate::Refused,
            "{}",
            p.id
        );
    }
}
