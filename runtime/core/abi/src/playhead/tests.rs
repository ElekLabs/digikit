use super::*;
use std::vec;
use std::vec::Vec;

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

#[derive(Default)]
struct Fake {
    word: u32,
    sent: Vec<u32>,
    fail: bool,
    absent: bool,
}
impl Host for Fake {
    fn publish(&mut self, wire: u32) -> Result<(), Error> {
        if self.absent || self.fail {
            return Err(Error::NoSource);
        }
        self.sent.push(wire);
        Ok(())
    }
    fn raw(&mut self) -> Result<u32, Error> {
        if self.absent {
            return Err(Error::NoSource);
        }
        Ok(self.word)
    }
}

#[test]
fn a_host_without_a_source_fails_loudly_in_both_calls() {
    let mut p = Playhead::new(Fake {
        absent: true,
        ..Fake::default()
    });
    assert_eq!(p.select(3), Err(Error::NoSource));
    assert_eq!(p.selected(), None, "a refused selection is not made");
}

#[test]
fn the_owner_gives_the_position_of_the_selected_track_only() {
    let mut p = Playhead::new(Fake {
        word: pack(3, 77),
        ..Fake::default()
    });
    assert_eq!(
        p.position(3),
        Err(Error::NotSelected),
        "nothing selected: nothing published"
    );
    p.select(3).unwrap();
    assert_eq!(
        p.position(3),
        Ok(Position {
            frame: 77,
            active: true
        })
    );
    assert_eq!(p.position(2), Err(Error::NotSelected));
}

#[test]
fn a_word_left_by_the_previous_track_is_not_the_new_tracks_position() {
    let mut p = Playhead::new(Fake {
        word: pack(3, 77),
        ..Fake::default()
    });
    p.select(3).unwrap();
    p.select(4).unwrap();
    assert_eq!(p.position(4), Ok(Position::SILENT));
}

#[test]
fn selecting_and_clearing_twice_sends_once() {
    let mut p = Playhead::new(Fake::default());
    p.select(4).unwrap();
    p.select(4).unwrap();
    p.clear().unwrap();
    p.clear().unwrap();
    assert_eq!(p.host.sent, vec![5, 0]);
}

#[test]
fn a_failed_publish_leaves_the_selection_as_it_was_and_the_retry_sends() {
    let mut p = Playhead::new(Fake::default());
    p.select(1).unwrap();
    p.host.fail = true;
    assert_eq!(p.select(2), Err(Error::NoSource));
    assert_eq!(p.selected(), Some(1));
    p.host.fail = false;
    p.select(2).unwrap();
    assert_eq!(p.host.sent, vec![2, 3]);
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
