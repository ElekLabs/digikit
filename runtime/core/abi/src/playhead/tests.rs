use super::*;
use std::vec::Vec;
use std::{format, vec};

#[test]
fn a_packed_word_reads_back_with_its_slot_and_frame() {
    let w = stamped(pack(9, 123_456), 2);
    assert_eq!(
        unpack(w, 2),
        Ok(Position {
            frame: 123_456,
            slot: 9,
            active: true
        })
    );
}

#[test]
fn every_slot_and_the_last_exact_frame_survive_the_word() {
    for slot in 0..SLOTS {
        let w = stamped(pack(slot, FRAME_MAX - 1), 1);
        let p = unpack(w, 1).unwrap();
        assert_eq!((p.slot, p.frame), (slot, FRAME_MAX - 1));
    }
}

#[test]
fn a_word_of_another_generation_is_not_this_selections_position() {
    for g in 0..GENERATIONS {
        for other in (0..GENERATIONS).filter(|o| *o != g) {
            assert_eq!(unpack(stamped(pack(5, 10), g), other), Ok(Position::SILENT));
        }
    }
}

#[test]
fn a_word_that_is_not_active_is_silent_whatever_it_carries() {
    for g in 0..GENERATIONS {
        assert_eq!(unpack(stamped(0, g), g), Ok(Position::SILENT));
    }
}

#[test]
fn a_frame_that_does_not_fit_is_clamped_and_refused_never_wrapped() {
    assert_eq!(unpack(pack(3, FRAME_MAX), 0), Err(Error::Range));
    assert_eq!(unpack(pack(3, FRAME_MAX + 1), 0), Err(Error::Range));
    assert_eq!(unpack(pack(3, u32::MAX), 0), Err(Error::Range));
    // the slot and the generation are not touched by a long frame
    assert_eq!(pack(3, u32::MAX) >> FRAME_BITS & 0xf, 3);
    assert_eq!(generation_of(pack(3, u32::MAX)), 0);
}

#[test]
fn a_cursor_past_the_word_is_refused_at_every_redraw_and_reported_once() {
    let mut p = Playhead::new(Fake::default());
    p.select(2).unwrap();
    // a sample longer than 25 bits of frames: the voice clamps its cursor to the last frame the word carries
    p.host.word = stamped(pack(4, u32::MAX), p.selection.generation());
    let mut news = 0;
    for _ in 0..5 {
        let e = p.position(2).unwrap_err();
        assert_eq!(e, Error::Range);
        news += p.first_refusal(e) as u32;
    }
    assert_eq!(news, 1, "one report for five redraws");
    assert_eq!(Error::Range.cause(), 4);
}

#[test]
fn a_slot_past_the_word_has_no_word() {
    assert_eq!(pack(SLOTS, 1), 0);
}

#[test]
fn the_generation_goes_into_its_two_bits_only() {
    let w = pack(15, 1234);
    for g in 0..GENERATIONS {
        let s = stamped(w, g);
        assert_eq!(generation_of(s), g);
        assert_eq!(s & !(3 << GENERATION_SHIFT), w);
    }
    // a host that restamps a word replaces the generation
    assert_eq!(stamped(stamped(w, 3), 1), stamped(w, 1));
}

#[derive(Default)]
struct Fake {
    word: u32,
    sent: Vec<u32>,
    fail: bool,
    absent: bool,
    /// The link has no answer (`raw` is `None`).
    down: bool,
}
impl Host for Fake {
    fn publish(&mut self, wire: u32) -> Result<(), Error> {
        if self.absent || self.fail {
            return Err(Error::NoSource);
        }
        self.sent.push(wire);
        Ok(())
    }
    fn raw(&mut self) -> Result<Option<u32>, Error> {
        if self.absent {
            return Err(Error::NoSource);
        }
        Ok((!self.down).then_some(self.word))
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
    let mut p = Playhead::new(Fake::default());
    assert_eq!(
        p.position(3),
        Err(Error::NotSelected),
        "nothing selected: nothing published"
    );
    p.select(3).unwrap();
    let g = p.selection.generation();
    p.host.word = stamped(pack(6, 77), g);
    assert_eq!(
        p.position(3),
        Ok(Position {
            frame: 77,
            slot: 6,
            active: true
        })
    );
    assert_eq!(p.position(2), Err(Error::NotSelected));
}

#[test]
fn a_word_left_by_the_previous_track_is_not_the_new_tracks_position() {
    let mut p = Playhead::new(Fake::default());
    p.select(3).unwrap();
    p.host.word = stamped(pack(6, 77), p.selection.generation());
    p.select(4).unwrap();
    // the link still shows the word made for track 3
    assert_eq!(p.position(4), Ok(Position::SILENT));
    p.host.word = stamped(pack(1, 5), p.selection.generation());
    assert_eq!(p.position(4).unwrap().slot, 1);
}

#[test]
fn selecting_and_clearing_twice_sends_once() {
    let mut p = Playhead::new(Fake::default());
    p.select(4).unwrap();
    p.select(4).unwrap();
    p.clear().unwrap();
    p.clear().unwrap();
    // generation 1 with track 4 (+1), then the same generation with none
    assert_eq!(p.host.sent, vec![5 | 1 << 29, 1 << 29]);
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
    assert_eq!(p.host.sent, vec![2 | 1 << 29, 3 | 2 << 29]);
}

#[test]
fn selecting_twice_is_harmless_and_none_publishes_nothing() {
    let mut s = Selection::new();
    assert_eq!(s.wire(), 0, "none selected: nothing is published");
    assert!(s.select(4));
    assert!(!s.select(4), "the same track again changes nothing");
    assert_eq!(s.wire(), 5 | 1 << 29);
    assert!(s.select(0));
    assert_eq!(s.wire() & WIRE_TRACK_MASK, 1, "track 0 is not the word 0");
    assert!(s.clear());
    assert!(!s.clear());
    assert_eq!(s.wire() & WIRE_TRACK_MASK, 0);
}

#[test]
fn a_track_past_the_word_is_not_selected() {
    let mut s = Selection::new();
    assert!(!s.select(TRACKS));
    assert_eq!(s.selected(), None);
    let mut p = Playhead::new(Fake::default());
    assert_eq!(p.select(TRACKS), Err(Error::Track));
}

/// The proof that two bits cannot mistake a stale word: whatever the host leaves on the link, a generation that is handed out was not on it. The model is the link holding the
/// word of any generation handed out since the last one it was seen to carry, and the owner is driven by an adversary that selects as often as it can and reads when it likes.
#[test]
fn a_generation_is_never_handed_out_while_a_word_of_it_may_be_on_the_link() {
    // a deterministic walk over every pattern of up to 9 steps: 0 reads the link (the host has caught up to the latest generation), 1 selects the next track,
    // 2 reads the link while it still shows the oldest unseen word
    for pattern in 0u32..3u32.pow(9) {
        let mut p = Playhead::new(Fake::default());
        let mut on_link = vec![0u32]; // generations that may be on the link
        let mut track = 0;
        let mut p3 = pattern;
        for _ in 0..9 {
            let step = p3 % 3;
            p3 /= 3;
            match step {
                1 => {
                    track = (track + 1) % TRACKS;
                    let before = p.selection.generation();
                    p.select(track).unwrap();
                    let now = p.selection.generation();
                    if now != before {
                        assert!(
                            !on_link.contains(&now),
                            "pattern {pattern}: generation {now} handed out while on the link {on_link:?}"
                        );
                        on_link.push(now);
                    }
                }
                0 => {
                    // the host caught up: the link shows the sent generation only
                    on_link = vec![p.selection.generation()];
                    p.host.word = stamped(0, p.selection.generation());
                    let _ = p.position(track);
                }
                _ => {
                    p.host.word = stamped(0, on_link[0]);
                    let _ = p.position(track);
                }
            }
        }
    }
}

#[test]
fn the_fourth_selection_without_an_answer_waits_and_goes_when_the_link_shows_the_third() {
    let mut p = Playhead::new(Fake::default());
    for t in 1..=3 {
        p.select(t).unwrap();
    }
    assert_eq!(p.selection.generation(), 3);
    p.select(4).unwrap();
    assert_eq!(p.selected(), Some(3), "waiting: not sent");
    assert_eq!(p.host.sent.len(), 3);
    assert_eq!(
        p.position(4),
        Ok(Position::SILENT),
        "a waiting track is silent"
    );
    assert_eq!(
        p.position(3),
        Ok(Position::SILENT),
        "track 3 is still the published one"
    );
    // the link still shows the oldest word: nothing changes
    p.host.word = stamped(pack(1, 1), 1);
    assert_eq!(p.position(4), Ok(Position::SILENT));
    assert_eq!(p.host.sent.len(), 3);
    // the link shows the generation of track 3: track 4 goes out as generation 0
    p.host.word = stamped(0, 3);
    assert_eq!(p.position(4), Ok(Position::SILENT));
    assert_eq!(p.selected(), Some(4));
    assert_eq!(p.host.sent.last(), Some(&5));
    // a word of the old generation 0 cannot be mistaken: the link still holds generation 3
    assert_eq!(p.position(4), Ok(Position::SILENT));
}

#[test]
fn clearing_cancels_a_waiting_track() {
    let mut p = Playhead::new(Fake::default());
    for t in 1..=4 {
        p.select(t).unwrap();
    }
    p.clear().unwrap();
    p.host.word = stamped(0, 3);
    assert_eq!(p.position(4), Err(Error::NotSelected));
    assert_eq!(p.selected(), None);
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
    assert_eq!(number("DK_PLAYHEAD_SLOT_SHIFT"), SLOT_SHIFT);
    assert_eq!(number("DK_PLAYHEAD_SLOTS"), SLOTS);
    assert_eq!(number("DK_PLAYHEAD_FRAME_MAX"), FRAME_MAX);
    assert_eq!(number("DK_PLAYHEAD_GENERATION_SHIFT"), GENERATION_SHIFT);
    assert_eq!(number("DK_PLAYHEAD_GENERATIONS"), GENERATIONS);
    assert_eq!(number("DK_PLAYHEAD_WIRE_TRACK_MASK"), WIRE_TRACK_MASK);
    assert_eq!(pack(5, 123_456), 0x8a01_e240);
}

/// The SHARC macro builds the word in `sdk/dsp/contract/dk_playhead.inc`; the block tail of core/dsp-link adds the generation and splits the track from the selection word. Their masks, shifts and
/// active bit are the layout of `pack`; the rig test of SHOT's voice (`playhead-newest.rig.test.ts`) checks the word the real macro publishes against the vector asserted above.
#[test]
fn the_sharc_macro_names_the_layout_of_pack() {
    let inc = include_str!("../../../../../sdk/dsp/contract/dk_playhead.inc");
    let number_after_text = |text: &'static str, key: &str| -> &'static str {
        let at = text
            .find(key)
            .unwrap_or_else(|| panic!("no `{key}` in the source"));
        let rest = &text[at + key.len()..];
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        &rest[..end]
    };
    let hex = |text, key| u32::from_str_radix(number_after_text(text, key), 16).unwrap();
    assert_eq!(hex(inc, "T0 = 0x"), FRAME_MAX);
    assert_eq!(
        number_after_text(inc, "T0 = LSHIFT T0 BY -")
            .parse::<u32>()
            .unwrap(),
        32 - 4 - SLOT_SHIFT,
        "the slot is moved up 28 and down to its place: the high bits fall off"
    );
    assert_eq!(
        1u32 << number_after_text(inc, "T1 = BSET T1 BY ")
            .parse::<u32>()
            .unwrap(),
        ACTIVE
    );
    let link = include_str!("../../../../platform/dsp-link/src/dsp/dsp-link.inc");
    for line in [
        format!("R4 = {WIRE_TRACK_MASK:#x};"),
        format!("R4 = {:#x};", (GENERATIONS - 1) << GENERATION_SHIFT),
    ] {
        assert!(link.contains(&line), "core/dsp-link has no `{line}`");
    }
    let wire = include_str!("../../../../platform/peer-audio/src/wire.h");
    let wire_number = |name: &str| -> u32 {
        let line = wire
            .lines()
            .find(|l| l.starts_with(&format!("#define {name} ")))
            .unwrap_or_else(|| panic!("wire.h has no {name}"));
        let text = line
            .split_whitespace()
            .nth(2)
            .unwrap()
            .trim_end_matches('u');
        u32::from_str_radix(text.strip_prefix("0x").unwrap(), 16).unwrap()
    };
    assert_eq!(wire_number("PEER_PLAYHEAD_TRACK_MASK"), WIRE_TRACK_MASK);
    assert_eq!(
        wire_number("PEER_PLAYHEAD_GENERATION_MASK"),
        (GENERATIONS - 1) << GENERATION_SHIFT
    );
}

#[test]
fn a_link_with_no_answer_is_not_an_answer_of_generation_zero() {
    let mut p = Playhead::new(Fake::default());
    for t in 1..=3 {
        p.select(t).unwrap();
    }
    // four selections wrap the generation to 0: the fourth waits for a word of generation 3
    p.select(4).unwrap();
    assert_eq!(p.selected(), Some(3));
    // the link is down: no answer, and the selection still waits (word 0 of generation 0 would not reset the lag only by accident of the generation)
    p.host.down = true;
    assert_eq!(p.position(3), Ok(Position::SILENT));
    assert_eq!(p.position(4), Ok(Position::SILENT));
    assert_eq!(p.selected(), Some(3), "no answer lets nothing go out");
    // the same word, now an answer of generation 3, lets it go
    p.host.down = false;
    p.host.word = stamped(0, 3);
    assert_eq!(p.position(4), Ok(Position::SILENT));
    assert_eq!(p.selected(), Some(4));
}

#[test]
fn no_answer_leaves_the_lag_where_it_was_and_an_answer_of_the_generation_resets_it() {
    let mut s = Selection::new();
    s.select(1);
    assert!(s.can_advance());
    s.select(2);
    s.select(3);
    assert!(!s.can_advance());
    s.observe(None);
    assert!(!s.can_advance(), "no answer says nothing");
    // generation 3 now; a word of generation 0 (an answer of an earlier selection) is no help either
    s.observe(Some(0));
    assert!(!s.can_advance());
    s.observe(Some(stamped(0, 3)));
    assert!(s.can_advance());
}

#[test]
fn a_down_link_does_not_reset_the_lag_of_generation_zero() {
    let mut s = Selection::new();
    s.select(1);
    s.observe(Some(stamped(0, 1)));
    // generations 2, 3 and 0 are handed out since the link showed 1
    s.select(2);
    s.select(3);
    s.select(4);
    assert_eq!(s.generation(), 0);
    assert!(!s.can_advance(), "three handed out since the link showed 1");
    s.observe(None);
    assert!(
        !s.can_advance(),
        "a link with no answer shows no generation"
    );
    s.observe(Some(0));
    assert!(s.can_advance(), "a real answer of generation 0 does");
}

#[test]
fn a_cleared_selection_needs_no_word_of_ours_before_the_next_one() {
    let mut p = Playhead::new(Fake::default());
    // three selections with no word read back: the fourth would wait
    for track in 0..3 {
        p.select(track).unwrap();
    }
    p.clear().unwrap();
    // the link has taken the clear: the record holds the stock firmware's word, of no generation of ours
    p.host.word = 0x0000_1234;
    p.select(3).unwrap();
    assert_eq!(p.selected(), Some(3));
}
