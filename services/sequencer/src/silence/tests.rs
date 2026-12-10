use super::*;
use dkrt_test_support::FakeCore;
use std::sync::Mutex;

/// The mask is one static per process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

#[test]
fn a_published_mask_silences_exactly_its_tracks() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    Silence::publish(&core, 0b1010);
    let admitted: std::vec::Vec<u32> = (0..MASK_BITS)
        .filter(|&t| Silence::admits(&core, t))
        .collect();
    assert_eq!(
        admitted,
        (0..MASK_BITS)
            .filter(|t| ![1, 3].contains(t))
            .collect::<std::vec::Vec<_>>()
    );
    Silence::publish(&core, 0b1010);
    assert!(
        !Silence::admits(&core, 1),
        "publishing again changes nothing"
    );
    Silence::publish(&core, 0);
    assert!(Silence::admits(&core, 1));
}

#[test]
fn a_track_outside_the_mask_is_never_silenced() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    Silence::publish(&core, u16::MAX);
    assert!(Silence::admits(&core, MASK_BITS));
    assert!(Silence::admits(&core, 99));
    Silence::publish(&core, 0);
}
