use crate::device_knobs::DeviceKnobs;
use crate::fake::{FakeHost, FACTS};
use dkrt_abi::parameter::Track;
use dkrt_test_support::FakeCore;

#[test]
fn another_filter_type_sound_name_or_kit_name_is_another_sound() {
    let core = FakeCore::new();
    core.track_types.borrow_mut().insert(0, 2);
    let mut knobs = DeviceKnobs::new(FakeHost::new(), FACTS);
    let mut mark = |filter: u8, named: (u8, u8)| {
        knobs.host().filter.set(filter);
        knobs.host().named.set(named);
        knobs.sound_mark(&core, Track(0)).unwrap()
    };
    let first = mark(0, (b'A', b'K'));
    assert_eq!(mark(0, (b'A', b'K')), first);
    assert_ne!(mark(1, (b'A', b'K')), first);
    assert_ne!(mark(0, (b'B', b'K')), first);
    assert_ne!(mark(0, (b'A', b'L')), first);
}
