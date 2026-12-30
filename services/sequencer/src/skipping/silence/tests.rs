use super::*;
use dkrt_test_support::FakeCore;

#[test]
fn a_published_mask_silences_exactly_its_tracks() {
    let core = FakeCore::new();
    let silence = Silence::new();
    silence.publish(&core, 0b1010);
    let admitted: std::vec::Vec<u32> = (0..MASK_BITS)
        .filter(|&t| silence.admits(&core, t))
        .collect();
    assert_eq!(
        admitted,
        (0..MASK_BITS)
            .filter(|t| ![1, 3].contains(t))
            .collect::<std::vec::Vec<_>>()
    );
    silence.publish(&core, 0b1010);
    assert!(
        !silence.admits(&core, 1),
        "publishing again changes nothing"
    );
    silence.publish(&core, 0);
    assert!(silence.admits(&core, 1));
}

#[test]
fn a_track_outside_the_mask_is_never_silenced() {
    let core = FakeCore::new();
    let silence = Silence::new();
    silence.publish(&core, u16::MAX);
    assert!(silence.admits(&core, MASK_BITS));
    assert!(silence.admits(&core, 99));
}
