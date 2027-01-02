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
        [
            Some(Kind::Digital),
            Some(Kind::Analog),
            Some(Kind::Fx),
            None
        ]
    );
    assert_eq!(tracks.track(8).unwrap().to_string(), "Track 9");
    assert_eq!(tracks.track(12).unwrap().to_string(), "FX");
}

#[test]
fn a_track_that_is_there_is_not_for_that_reason_written() {
    let tracks = Tracks::build(&TRACKS).unwrap();
    let written: Vec<u8> = tracks
        .all()
        .filter(|t| t.writable())
        .map(|t| t.number())
        .collect();
    assert_eq!(written, [0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn the_fx_track_comes_last() {
    let groups = [
        TrackGroup::fx("FX", true),
        TrackGroup::digital(8, "Track {n}"),
    ];
    assert_eq!(Tracks::build(&groups).unwrap_err(), TracksError::FxNotLast);
}

#[test]
fn a_group_of_no_track_is_refused() {
    let groups = [TrackGroup::digital(0, "Track {n}")];
    assert_eq!(Tracks::build(&groups).unwrap_err(), TracksError::Empty);
}

#[test]
fn more_groups_or_tracks_than_a_device_can_hold_are_refused() {
    let groups = [TrackGroup::digital(1, "Track {n}"); MAX_GROUPS + 1];
    assert_eq!(Tracks::build(&groups).unwrap_err(), TracksError::TooMany);
    let tracks = [TrackGroup::digital(200, "Track {n}"); 2];
    assert_eq!(Tracks::build(&tracks).unwrap_err(), TracksError::TooMany);
}
