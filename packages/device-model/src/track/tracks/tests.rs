use super::*;

const TRACKS: [TrackGroup<'static>; 3] = [
    TrackGroup::digital(8, "Track {n}"),
    TrackGroup::analog(4, "Track {n}"),
    TrackGroup::fx("FX", false),
];

#[test]
fn the_numbers_follow_the_order_of_the_groups() {
    let tracks = Tracks::build(&TRACKS).unwrap();
    let kinds: [Option<Kind>; 4] = [7, 8, 12, 13].map(|n| tracks.track(n).map(|t| t.kind()));
    assert_eq!(
        kinds,
        [Some(Kind::Digital), Some(Kind::Analog), Some(Kind::Fx), None]
    );
    assert_eq!((tracks.sound_tracks(), tracks.fx_track()), (12, Some(12)));
    assert_eq!(tracks.track(8).unwrap().to_string(), "Track 9");
    assert_eq!(tracks.track(12).unwrap().to_string(), "FX");
}

#[test]
fn a_track_that_is_there_is_not_for_that_reason_written() {
    let tracks = Tracks::build(&TRACKS).unwrap();
    let written: Vec<u8> = (0..=u8::MAX).filter(|n| tracks.writable(*n)).collect();
    assert_eq!(written, [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(tracks.written_sound_tracks(), Some(8));
}

#[test]
fn written_tracks_behind_others_are_no_count() {
    let groups = [TrackGroup::analog(4, "Track {n}"), TrackGroup::digital(8, "Track {n}")];
    assert_eq!(Tracks::build(&groups).unwrap().written_sound_tracks(), None);
}

#[test]
fn the_fx_track_comes_last() {
    let groups = [TrackGroup::fx("FX", true), TrackGroup::digital(8, "Track {n}")];
    assert_eq!(Tracks::build(&groups).unwrap_err(), TracksError::FxNotLast);
}
