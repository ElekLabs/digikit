use super::*;

#[test]
fn a_muted_track_is_muted_and_the_others_are_not() {
    let mut m = TrackMute::new();
    m.mute(3).unwrap();
    assert!(m.is_muted(3) && !m.is_muted(2));
}

#[test]
fn merge_mutes_what_either_mutes() {
    let (mut a, mut b) = (TrackMute::new(), TrackMute::new());
    a.mute(1).unwrap();
    b.mute(2).unwrap();
    a.merge(&b);
    assert!(a.is_muted(1) && a.is_muted(2) && !a.is_muted(3));
    assert!(!a.is_empty() && TrackMute::new().is_empty());
}

#[test]
fn unmute_and_clear_release_tracks() {
    let mut m = TrackMute::new();
    m.mute(0).unwrap();
    m.mute(15).unwrap();
    m.unmute(0).unwrap();
    assert!(!m.is_muted(0) && m.is_muted(15));
    m.clear();
    assert!(!m.is_muted(15));
}

#[test]
fn a_track_outside_the_mask_is_never_muted() {
    let mut m = TrackMute::new();
    assert_eq!(TrackMute::check(16), Err(dkrt_sdk::E_RANGE));
    assert_eq!(m.mute(16), Err(dkrt_sdk::E_RANGE));
    assert_eq!(m.unmute(40), Err(dkrt_sdk::E_RANGE));
    assert!(!m.is_muted(16) && !m.is_muted(40));
    assert!(m.is_empty());
}
