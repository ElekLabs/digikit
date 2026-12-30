use super::*;
use crate::fake::control;
use crate::mappings::{Mapping, ANY_MACHINE, CC, STOCK};
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::profiles;
use dkrt_test_support::FakeCore;
use std::boxed::Box;
use std::vec::Vec;

#[test]
fn the_value_goes_from_one_end_to_the_other_also_inverted() {
    assert_eq!((scale(0, 127, 0), scale(0, 127, 127)), (0, 127 << 8));
    assert_eq!(scale(0, 127, 64), 64 << 8);
    assert_eq!(
        (scale(20, 110, 0), scale(20, 110, 127)),
        (20 << 8, 110 << 8)
    );
    assert_eq!(
        (scale(110, 20, 0), scale(110, 20, 127)),
        (110 << 8, 20 << 8)
    );
    for v in 0..=127 {
        assert_eq!(scale(20, 110, v), scale(110, 20, 127 - v), "{v}");
    }
}

#[test]
fn each_live_mapping_of_the_channel_and_number_answers() {
    let core = FakeCore::new();
    let mappings = Box::leak(Box::new(Mappings::new()));
    let entry = |channel: u8, number, track: u8, code| Mapping {
        number,
        source: CC << 4 | channel,
        target: STOCK << 5 | track,
        to: 127,
        code,
        ..Mapping::NONE
    };
    // SAFETY: one thread
    unsafe {
        mappings.load(&core).unwrap();
        for e in [
            entry(0, 20, 0, 36),
            entry(0, 20, 1, 37),
            entry(1, 20, 0, 38),
            entry(0, 21, 0, 39),
            entry(0, 20, 2, 40),
        ] {
            let limits = TrackLimits::of(profiles::DT2.id).unwrap();
            mappings.add(&core, &e, limits).unwrap();
        }
    }
    let live = |code| Mappings::word(code, ANY_MACHINE);
    // the last one stays dead
    for (slot, code) in [(0, 36), (1, 37), (2, 38), (3, 39)] {
        mappings.set_live(slot, live(code));
    }
    let of = |message| -> Vec<(u32, u32, i32)> {
        let mut from = 0;
        std::iter::from_fn(|| {
            let (slot, a) = route(mappings, from, &control(message))?;
            from = slot + 1;
            let Hit::Turn(a) = a else { return None };
            Some((a.code, a.track, a.raw))
        })
        .collect()
    };
    let actions = of([0xb0, 20, 100]);
    assert_eq!(actions, [(36, 0, 100 << 8), (37, 1, 100 << 8)]);
    assert_eq!(of([0xb0, 22, 100]), []);
    assert_eq!(of([0xb2, 20, 100]), []);
}
