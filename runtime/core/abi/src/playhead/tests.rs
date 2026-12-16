use super::*;

#[test]
fn a_packed_word_reads_back_for_its_track() {
    let w = pack(5, 123_456);
    assert_eq!(
        unpack(w, 5),
        Ok(Position {
            frame: 123_456,
            active: true
        })
    );
}

#[test]
fn a_word_of_another_track_is_not_this_tracks_position() {
    assert_eq!(unpack(pack(5, 10), 6), Ok(Position::SILENT));
}

#[test]
fn the_word_zero_is_silent_for_every_track() {
    for t in 0..TRACKS {
        assert_eq!(unpack(0, t), Ok(Position::SILENT));
    }
}

#[test]
fn the_frame_reaches_the_last_frame_a_word_carries_and_clamps_past_it() {
    assert_eq!(unpack(pack(15, FRAME_MAX), 15).unwrap().frame, FRAME_MAX);
    assert_eq!(unpack(pack(0, u32::MAX), 0).unwrap().frame, FRAME_MAX);
}

#[test]
fn a_track_past_the_word_has_no_word_and_no_answer() {
    assert_eq!(pack(TRACKS, 1), 0);
    assert_eq!(unpack(0, TRACKS), Err(Error::Track));
}

struct Fixed(Result<u32, Error>);
impl PositionSource for Fixed {
    fn raw(&mut self) -> Result<u32, Error> {
        self.0
    }
}

#[test]
fn a_source_without_a_word_fails_loudly() {
    assert_eq!(Fixed(Err(Error::NoSource)).read(3), Err(Error::NoSource));
}

#[test]
fn a_source_gives_the_position_of_the_asked_track() {
    let mut s = Fixed(Ok(pack(3, 77)));
    assert_eq!(
        s.read(3),
        Ok(Position {
            frame: 77,
            active: true
        })
    );
    assert_eq!(s.read(2), Ok(Position::SILENT));
}

#[test]
fn selecting_twice_is_harmless_and_none_publishes_nothing() {
    let mut s = Selection::new();
    assert_eq!(s.wire(), 0, "none selected: nothing is published");
    assert!(s.select(4));
    assert!(!s.select(4), "the same track again changes nothing");
    assert_eq!(s.wire(), 5);
    assert!(s.select(0));
    assert_eq!(s.wire(), 1, "track 0 is not the word 0");
    assert!(s.clear());
    assert!(!s.clear());
    assert_eq!(s.wire(), 0);
}

#[test]
fn a_track_past_the_word_is_not_selected() {
    let mut s = Selection::new();
    assert!(!s.select(TRACKS));
    assert_eq!(s.selected(), None);
}
