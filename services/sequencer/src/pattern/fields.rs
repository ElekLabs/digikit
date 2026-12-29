//! `PatternFields`: where the fields that decide a track's length are read from the firmware's live pattern (`cf.sequencer.value.pattern_ptr` and the offsets beside it).
//!
//! The crate is neutral: it names no address. The service file implements the trait over the port's values (`dks/src/firmware/pattern.rs`) and the crate's tests over a table, so
//! [`crate::pattern::track_length::TrackLength`] is host-tested with no firmware. One [`PatternFields::read`] takes the pattern pointer once and all four fields from that one record, so a pattern swap
//! between two reads cannot give a torn answer. The widths and signs are the firmware's own (the wrap test of the per-tick handler): see [`TrackFields`].
use dkrt_abi::provider::Status;

/// The four fields of one track's wrap test, as the firmware loads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackFields {
    /// The pattern's mode byte (`move.b`, tested for non-zero only).
    pub mode: u8,
    /// The pattern's length word (`mvs.w`: sign-extended, so 0x8000 and above are negative).
    pub pattern_length: i16,
    /// The track's own length word (`mvs.w`, as the pattern's).
    pub track_length: i16,
    /// The count byte of the track's step list (`move.b` then `mvz.b`: unsigned, 0 for none).
    pub step_list: u8,
}

pub trait PatternFields {
    /// The fields of `track`, from one snapshot of the live pattern. `E_NOT_FOUND` when the device's port lacks a field, `E_BUSY` when no pattern is live now (ask again),
    /// `E_RANGE` for a track outside the firmware's table.
    fn read(track: u32) -> Result<TrackFields, Status>;
}

/// Whether a step has a trig in the pattern the track plays now, for the trig-key LEDs (finding 205 section 5b): the same record choice as [`PatternFields::read`].
pub trait StepTrigs {
    /// `Ok(true)` when `step` of `track` carries a trig. The errors are those of [`PatternFields::read`].
    fn has_trig(track: u32, step: u32) -> Result<bool, Status>;
}

/// A pattern a test sets per thread: no firmware, no shared state between tests.
#[cfg(test)]
pub(crate) mod fake {
    use super::{PatternFields, StepTrigs, TrackFields};
    use core::cell::Cell;
    use dkrt_abi::provider::Status;
    use dkrt_sdk::{E_BUSY, E_NOT_FOUND, E_RANGE};

    #[derive(Clone, Copy, PartialEq)]
    enum State {
        NoPort,
        NoPattern,
        Live,
    }

    #[derive(Clone, Copy)]
    struct Pattern {
        state: State,
        length: i16,
        mode: u8,
        tracks: [(i16, u8); 16],
    }

    std::thread_local! {
        static PATTERN: Cell<Pattern> = const { Cell::new(Pattern { state: State::NoPort, length: 0, mode: 0, tracks: [(0, 0); 16] }) };
    }

    pub(crate) struct FakePattern;

    impl FakePattern {
        /// A live pattern of `mode` whose header length word is `length`; every track has its own length 0 and no step list.
        pub(crate) fn set(mode: u8, length: i16) {
            PATTERN.with(|p| {
                p.set(Pattern {
                    state: State::Live,
                    length,
                    mode,
                    tracks: [(0, 0); 16],
                })
            });
        }

        pub(crate) fn set_track(track: u32, length: i16, step_list: u8) {
            PATTERN.with(|p| {
                let mut all = p.get();
                all.tracks[track as usize] = (length, step_list);
                p.set(all);
            });
        }

        /// The firmware's pattern pointer is null: no pattern is live now.
        pub(crate) fn clear() {
            PATTERN.with(|p| {
                let mut all = p.get();
                all.state = State::NoPattern;
                p.set(all);
            });
        }

        /// The port has no such values (a device whose record lacks the field).
        pub(crate) fn absent() {
            PATTERN.with(|p| {
                let mut all = p.get();
                all.state = State::NoPort;
                p.set(all);
            });
        }
    }

    impl PatternFields for FakePattern {
        fn read(track: u32) -> Result<TrackFields, Status> {
            let p = PATTERN.with(Cell::get);
            match p.state {
                State::NoPort => Err(E_NOT_FOUND),
                State::NoPattern => Err(E_BUSY),
                State::Live => {
                    let (track_length, step_list) = *p.tracks.get(track as usize).ok_or(E_RANGE)?;
                    Ok(TrackFields {
                        mode: p.mode,
                        pattern_length: p.length,
                        track_length,
                        step_list,
                    })
                }
            }
        }
    }

    std::thread_local! {
        static TRIGS: Cell<(u16, bool)> = const { Cell::new((0, true)) };
    }

    /// Trigs a test sets per thread for track 1: one bit a step (bit n = step n, steps 0 to 15); `set_unreadable` makes the read fail.
    pub(crate) struct FakeTrigs;

    impl FakeTrigs {
        pub(crate) fn set(bits: u16) {
            TRIGS.with(|t| t.set((bits, true)));
        }

        pub(crate) fn set_unreadable() {
            TRIGS.with(|t| t.set((0, false)));
        }
    }

    impl StepTrigs for FakeTrigs {
        fn has_trig(track: u32, step: u32) -> Result<bool, Status> {
            let (bits, readable) = TRIGS.with(Cell::get);
            if !readable {
                return Err(E_BUSY);
            }
            Ok(track == 1 && step < 16 && bits >> step & 1 != 0)
        }
    }
}
