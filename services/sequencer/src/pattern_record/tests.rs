use super::*;
use core::cell::RefCell;
use std::collections::BTreeMap;

std::thread_local! {
    static MEMORY: RefCell<BTreeMap<usize, u8>> = const { RefCell::new(BTreeMap::new()) };
}

/// Memory a test fills per thread: a byte that was not set reads as 0xee, so a read at the wrong address shows.
struct Fake;

impl Fake {
    fn put(addr: usize, bytes: &[u8]) {
        MEMORY.with(|m| {
            for (i, b) in bytes.iter().enumerate() {
                m.borrow_mut().insert(addr + i, *b);
            }
        });
    }
    fn clear() {
        MEMORY.with(|m| m.borrow_mut().clear());
    }
}

impl Bytes for Fake {
    fn byte(addr: usize) -> u8 {
        MEMORY.with(|m| m.borrow().get(&addr).copied().unwrap_or(0xee))
    }
}

// the Syntakt numbers: an odd record size, so the tracks' fields sit at odd and even addresses by turns
const LAYOUT: Layout = Layout::new(0x499, 0x3c9, 0x458, 0x21374, 0x21379);
const PATTERN: usize = 0x4000;

#[test]
fn the_fields_come_from_the_header_and_the_tracks_own_record() {
    Fake::clear();
    Fake::put(PATTERN + 0x21379, &[1]);
    Fake::put(PATTERN + 0x21374, &[0x00, 0x20]);
    Fake::put(PATTERN + 2 * 0x499 + 0x3c9, &[0x00, 0x30]);
    Fake::put(PATTERN + 2 * 0x499 + 0x458, &[7]);
    let f = LAYOUT.fields::<Fake>(PATTERN, 2);
    assert_eq!(
        f,
        TrackFields {
            mode: 1,
            pattern_length: 32,
            track_length: 48,
            step_list: 7,
        }
    );
}

#[test]
fn a_word_at_an_odd_address_reads_as_the_two_bytes_that_are_there() {
    Fake::clear();
    assert_eq!((PATTERN + 0x3c9) % 2, 1);
    assert_eq!((PATTERN + 0x499 + 0x3c9) % 2, 0);
    Fake::put(PATTERN + 0x3c9, &[0x01, 0x02]);
    Fake::put(PATTERN + 0x499 + 0x3c9, &[0x03, 0x04]);
    assert_eq!(LAYOUT.fields::<Fake>(PATTERN, 0).track_length, 0x0102);
    assert_eq!(LAYOUT.fields::<Fake>(PATTERN, 1).track_length, 0x0304);
}

#[test]
fn a_word_keeps_its_sign() {
    Fake::clear();
    Fake::put(PATTERN + 0x21374, &[0xff, 0xf0]);
    assert_eq!(LAYOUT.fields::<Fake>(PATTERN, 0).pattern_length, -16);
}

#[test]
fn a_trig_is_bit_0_of_the_steps_flag_word_in_the_tracks_own_record() {
    Fake::clear();
    // track 2 of an odd record size, read a byte at a time (track 1 starts at an odd address)
    let odd = PATTERN + 2 * 0x499;
    assert_eq!(odd % 2, 0);
    Fake::put(odd + 2 * 5, &[0x00, 0x01]);
    Fake::put(odd + 2 * 6, &[0x00, 0x04]); // bit 2 (mute-like) is not a trig
    Fake::put(odd + 2 * 7, &[0x01, 0x00]); // a high byte bit is not either
    Fake::put(odd + 2 * 127, &[0x08, 0x81]);
    assert!(LAYOUT.has_trig::<Fake>(PATTERN, 2, 5));
    assert!(!LAYOUT.has_trig::<Fake>(PATTERN, 2, 6));
    assert!(!LAYOUT.has_trig::<Fake>(PATTERN, 2, 7));
    assert!(LAYOUT.has_trig::<Fake>(PATTERN, 2, 127));
    assert!(!LAYOUT.has_trig::<Fake>(PATTERN, 2, 4));
    assert!(
        !LAYOUT.has_trig::<Fake>(PATTERN, 1, 5),
        "another track's record"
    );
    assert!(!LAYOUT.has_trig::<Fake>(PATTERN, 2, 128), "past the table");
}

mod pattern_in_use {
    use super::super::pattern_in_use;
    use dkrt_sdk::E_BUSY;

    const LIVE: usize = 0x1000;
    const PREVIOUS: usize = 0x2000;

    #[test]
    fn no_switch_pending_plays_the_live_pattern() {
        assert_eq!(pattern_in_use(-1, LIVE, PREVIOUS), Ok(LIVE));
    }

    #[test]
    fn the_step_after_the_countdown_plays_the_live_pattern() {
        assert_eq!(pattern_in_use(0, LIVE, PREVIOUS), Ok(LIVE));
    }

    #[test]
    fn steps_left_on_the_previous_pattern_play_it() {
        assert_eq!(pattern_in_use(1, LIVE, PREVIOUS), Ok(PREVIOUS));
        assert_eq!(pattern_in_use(i8::MAX, LIVE, PREVIOUS), Ok(PREVIOUS));
    }

    #[test]
    fn before_the_first_start_the_live_pattern_answers() {
        // previous is null until the first start, the flag is 0 from the zeroed memory
        assert_eq!(pattern_in_use(0, LIVE, 0), Ok(LIVE));
    }

    #[test]
    fn a_pending_switch_with_no_previous_pattern_is_busy() {
        assert_eq!(pattern_in_use(3, LIVE, 0), Err(E_BUSY));
    }

    #[test]
    fn no_live_pattern_is_busy() {
        assert_eq!(pattern_in_use(-1, 0, PREVIOUS), Err(E_BUSY));
        assert_eq!(pattern_in_use(0, 0, PREVIOUS), Err(E_BUSY));
    }
}

#[test]
fn the_trigs_and_the_muted_trigs_come_from_the_flag_words_of_the_track() {
    Fake::clear();
    let record = PATTERN + 2 * 0x499;
    let word = |step: usize, flags: u16| Fake::put(record + 2 * step, &flags.to_be_bytes());
    // every word starts empty: the fake's unset bytes read as 0xee, which would be a trig
    for step in 0..128 {
        word(step, 0);
    }
    word(0, 0x0381); // a trig from the panel: sounds
    word(5, 0x7801); // a muted trig: the trig bit, the four override bits, none of the four own bits
    word(6, 0x7981); // an override on and an own bit on: not muted
    word(127, 0x0001); // a bare trig
    word(7, 0x7800); // overrides without a trig: no trig, not muted
    let t = LAYOUT.trigs::<Fake>(PATTERN, 2);
    let set = |steps: &[u32]| {
        steps
            .iter()
            .fold(crate::StepSet::default(), |all, &s| all.with(s))
    };
    assert_eq!(t.trigs(), set(&[0, 5, 6, 127]));
    assert_eq!(t.muted(), set(&[5]));
}
