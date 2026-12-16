use super::*;
use std::vec::Vec;
use std::{format, vec};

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

#[test]
fn a_refusal_is_news_once_for_each_cause_until_the_selection_changes() {
    let mut p = Playhead::new(Fake::default());
    assert!(p.first_refusal(Error::NoSource));
    assert!(
        !p.first_refusal(Error::NoSource),
        "the second redraw is quiet"
    );
    assert!(p.first_refusal(Error::NotSelected), "another cause is news");
    p.select(2).unwrap();
    assert!(
        p.first_refusal(Error::NoSource),
        "a new selection starts again"
    );
    p.select(2).unwrap();
    assert!(
        !p.first_refusal(Error::NoSource),
        "the same selection again does not"
    );
}

/// The peer voices build the word in C (`dk_playhead_pack`, sdk/include/dk/host/playhead.h). The numbers of that header are the layout of `pack`, and the vector below is asserted by the host test of SHOT's peer voice
/// (the host test of a peer voice, `peer-frame-host.c`) against the C function.
#[test]
fn the_c_header_of_the_peer_voices_names_the_layout_of_pack() {
    let header = include_str!("../../../../../sdk/include/dk/host/playhead.h");
    let number = |name: &str| -> u32 {
        let line = header
            .lines()
            .find(|l| l.starts_with(&format!("#define {name} ")))
            .unwrap_or_else(|| panic!("playhead.h has no {name}"));
        let text = line
            .split_whitespace()
            .nth(2)
            .unwrap()
            .trim_end_matches('u');
        match text.strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16).unwrap(),
            None => text.parse().unwrap(),
        }
    };
    assert_eq!(number("DK_PLAYHEAD_ACTIVE"), ACTIVE);
    assert_eq!(number("DK_PLAYHEAD_TRACK_SHIFT"), TRACK_SHIFT);
    assert_eq!(number("DK_PLAYHEAD_TRACKS"), TRACKS);
    assert_eq!(number("DK_PLAYHEAD_FRAME_MAX"), FRAME_MAX);
    assert_eq!(pack(5, 123_456), 0xa801_e240);
}

/// The SHARC macro builds the word in `sdk/dsp/contract/dk_playhead.inc`. Its mask, track shift and active bit are the layout of `pack`; the rig test of SHOT's voice
/// (`playhead-newest.rig.test.ts`) checks the word the real macro publishes against the vector asserted above (`pack(5, 123_456)`).
#[test]
fn the_sharc_macro_names_the_layout_of_pack() {
    let inc = include_str!("../../../../../sdk/dsp/contract/dk_playhead.inc");
    let number_after_text = |key: &str| -> &str {
        let at = inc
            .find(key)
            .unwrap_or_else(|| panic!("the macro has no `{key}`"));
        let rest = &inc[at + key.len()..];
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        &rest[..end]
    };
    let number_after = |key: &str| -> u32 { number_after_text(key).parse().unwrap() };
    assert_eq!(
        u32::from_str_radix(number_after_text("T0 = 0x"), 16).unwrap(),
        FRAME_MAX
    );
    assert_eq!(number_after("T0 = LSHIFT TRACK BY "), TRACK_SHIFT);
    assert_eq!(1u32 << number_after("T1 = BSET T1 BY "), ACTIVE);
}
