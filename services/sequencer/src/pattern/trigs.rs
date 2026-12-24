//! `PatternTrigs`: the trigs of a track in the firmware's pattern, read and changed one step at a time (finding 213 section 3).
//!
//! The crate is neutral: the service file implements the trait over the firmware's setters (`dks/src/firmware/pattern/trigs.rs`) and the tests over a table, so [`crate::sequencer::Sequencer`]'s two verbs are host-tested with no firmware. A
//! change goes through the firmware's own per-step setters, never a write of the flag word: they keep the note records and the locks right, tell the UI, and mark the project as changed. They run in the UI task and take 1 to 3 ms a step.
use crate::pattern::step_set::StepSet;
use crate::shaping::step_mask::MASK_BYTES;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_BUSY;

/// Which steps of a track carry a trig and which of those are muted, 128 steps each (bit `s` is step `s`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackTrigs {
    trigs: StepSet,
    muted: StepSet,
}

impl TrackTrigs {
    /// `muted` counts only where there is a trig.
    pub fn new(trigs: StepSet, muted: StepSet) -> TrackTrigs {
        TrackTrigs {
            trigs,
            muted: muted.and(&trigs),
        }
    }

    /// Only the steps below `length`: the flag table of a track holds more words than the track plays (a Syntakt track has 64), and what lies past the length is not a trig.
    pub fn below(&self, length: u32) -> TrackTrigs {
        let kept = StepSet::below(length);
        TrackTrigs::new(self.trigs.and(&kept), self.muted)
    }

    pub fn trigs(&self) -> StepSet {
        self.trigs
    }

    pub fn muted(&self) -> StepSet {
        self.muted
    }

    /// The two sets as the 16-byte masks of the SDK.
    pub fn masks(&self) -> ([u8; MASK_BYTES], [u8; MASK_BYTES]) {
        (self.trigs.bytes(), self.muted.bytes())
    }
}

/// Whether the Track object the setters would write (its data pointer `data`) is the record the tick reads (`record`): `E_BUSY` when not (a queued switch, a chain), and nothing is written.
pub fn same_record(data: usize, record: usize) -> Result<(), Status> {
    if data == record {
        Ok(())
    } else {
        Err(E_BUSY)
    }
}

pub trait PatternTrigs {
    /// What the setters write: the firmware's Track object of one pattern, resolved once for a whole edit.
    type Target: Copy;

    /// The trigs of `track` in the pattern it plays now. `E_NOT_FOUND` when the port lacks a field, `E_BUSY` when no pattern is live now (ask again), `E_RANGE` for a track the firmware lacks.
    fn read(track: u32) -> Result<TrackTrigs, Status>;

    /// The Track object the setters would write for `track`, checked against the record the tick reads for it: `E_BUSY` when it is not (another pattern is selected, or a switch is queued; nothing is written),
    /// and the trigs of that same record, read from the one resolution (a tick between a separate read and this call could pick another pattern).
    /// Taken once, before the first step of an edit, and passed to every setter call: the edit lands whole in the pattern that played when it began, whatever the user selects meanwhile.
    fn target(track: u32) -> Result<(Self::Target, TrackTrigs), Status>;

    /// A trig on `step`, with the track's defaults; on a muted trig it unmutes (the firmware's set clears the override bits) and keeps the notes and locks.
    fn set(target: Self::Target, step: u32);

    /// Take the trig of `step` away with its notes and locks.
    fn clear(target: Self::Target, step: u32);

    /// Mute the trig of `step`: it stays, with its notes and locks, and does not sound.
    fn mute(target: Self::Target, step: u32);
}

/// Two patterns' tables of trigs a test sets per thread (the playing one and one more), and the calls made on them.
#[cfg(test)]
pub(crate) mod fake {
    use super::{PatternTrigs, TrackTrigs};
    use crate::pattern::step_set::StepSet;
    use crate::pattern::trig_edit::Op;
    use core::cell::RefCell;
    use dkrt_abi::provider::Status;
    use dkrt_sdk::{E_BUSY, E_RANGE};
    use std::vec::Vec;

    struct State {
        tables: [TrackTrigs; 2],
        /// The pattern the setters write (the selected one) and the one the track plays.
        selected: usize,
        playing: usize,
        /// After this many calls the pattern `to` is selected and plays.
        switch_after: Option<(usize, usize)>,
        /// After this many reads or resolutions (`read`, `target`) the other pattern is selected and plays: a tick between two of them.
        switch_after_reads: Option<usize>,
        reads: usize,
        readable: bool,
        calls: Vec<(u32, u32, Op)>,
    }

    const EMPTY: TrackTrigs = TrackTrigs {
        trigs: StepSet::from_bytes([0; 16]),
        muted: StepSet::from_bytes([0; 16]),
    };

    std::thread_local! {
        static STATE: RefCell<State> = const { RefCell::new(State { tables: [EMPTY; 2], selected: 0, playing: 0, switch_after: None, switch_after_reads: None, reads: 0, readable: true, calls: Vec::new() }) };
    }

    /// One track (1) with the trigs a test gives the playing pattern 0; a call changes the table of the selected pattern as the firmware would.
    pub(crate) struct FakeTrigs;

    impl FakeTrigs {
        pub(crate) fn set_state(trigs: StepSet, muted: StepSet) {
            STATE.with(|s| {
                *s.borrow_mut() = State {
                    tables: [TrackTrigs::new(trigs, muted), EMPTY],
                    selected: 0,
                    playing: 0,
                    switch_after: None,
                    switch_after_reads: None,
                    reads: 0,
                    readable: true,
                    calls: Vec::new(),
                };
            });
        }

        /// The selected pattern is not the one that plays (a switch is queued).
        pub(crate) fn not_writable() {
            STATE.with(|s| s.borrow_mut().selected = 1);
        }

        /// After `calls` setter calls the user changes to pattern 1: it is selected and it plays.
        pub(crate) fn switch_after(calls: usize) {
            STATE.with(|s| s.borrow_mut().switch_after = Some((calls, 1)));
        }

        /// After `reads` more reads or resolutions the user changes to pattern 1, as a tick may between two of them.
        pub(crate) fn switch_after_reads(reads: usize) {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.switch_after_reads = Some(s.reads + reads);
            });
        }

        pub(crate) fn unreadable() {
            STATE.with(|s| s.borrow_mut().readable = false);
        }

        /// The trigs of pattern `pattern`.
        pub(crate) fn table(pattern: usize) -> TrackTrigs {
            STATE.with(|s| s.borrow().tables[pattern])
        }

        /// The trigs of the pattern that plays.
        pub(crate) fn state() -> TrackTrigs {
            STATE.with(|s| s.borrow().tables[s.borrow().playing])
        }

        pub(crate) fn calls() -> Vec<(u32, u32, Op)> {
            STATE.with(|s| s.borrow().calls.clone())
        }

        /// One read or resolution is done: the switch of `switch_after_reads` happens after the n-th.
        fn read_done(s: &mut State) {
            s.reads += 1;
            if s.switch_after_reads == Some(s.reads) {
                s.selected = 1;
                s.playing = 1;
            }
        }

        fn apply((track, at): (u32, usize), step: u32, op: Op) {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.calls.push((track, step, op));
                let bit = StepSet::default().with(step);
                let (trigs, muted) = (s.tables[at].trigs(), s.tables[at].muted());
                s.tables[at] = match op {
                    Op::Set => TrackTrigs::new(trigs.or(&bit), muted.without(&bit)),
                    Op::Clear => TrackTrigs::new(trigs.without(&bit), muted.without(&bit)),
                    Op::Mute => TrackTrigs::new(trigs, muted.or(&bit)),
                };
                if let Some((n, to)) = s.switch_after {
                    if s.calls.len() == n {
                        s.selected = to;
                        s.playing = to;
                    }
                }
            });
        }
    }

    impl PatternTrigs for FakeTrigs {
        type Target = (u32, usize);

        fn read(track: u32) -> Result<TrackTrigs, Status> {
            if track != 1 {
                return Err(E_RANGE);
            }
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                let read = if s.readable {
                    Ok(s.tables[s.playing])
                } else {
                    Err(E_BUSY)
                };
                FakeTrigs::read_done(&mut s);
                read
            })
        }

        fn target(track: u32) -> Result<((u32, usize), TrackTrigs), Status> {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                let resolved = if s.selected == s.playing {
                    Ok(((track, s.selected), s.tables[s.selected]))
                } else {
                    Err(E_BUSY)
                };
                FakeTrigs::read_done(&mut s);
                resolved
            })
        }

        fn set(target: (u32, usize), step: u32) {
            FakeTrigs::apply(target, step, Op::Set);
        }

        fn clear(target: (u32, usize), step: u32) {
            FakeTrigs::apply(target, step, Op::Clear);
        }

        fn mute(target: (u32, usize), step: u32) {
            FakeTrigs::apply(target, step, Op::Mute);
        }
    }
}

#[cfg(test)]
mod tests;
