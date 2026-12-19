//! `TrigEdit`: the steps of one track to set, to clear and to mute: three sets of 128 steps (bit `s` is step `s`, the order of the 16-byte masks of the step masks). Pure: no firmware, no state.
//!
//! What each means in the pattern (finding 213 sections 3 and 7): a *set* step gets a trig that takes the track's defaults (a muted trig is unmuted and keeps its notes and locks); a *clear* step loses its trig, its notes and its locks; a *mute* step keeps all
//! of them and does not sound. The edit refuses a step in two sets and, once the track's length is known, a step at or past it ([`TrigEdit::within`]). [`TrigEdit::changing`] drops the steps that would change nothing, so
//! an edit made twice does nothing the second time.
use crate::mask_bits;
use crate::pattern_trigs::TrackTrigs;
use crate::step_masks::{MASK_BYTES, STEPS};
use crate::step_set::StepSet;

/// Why an edit is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A step is in two of the three sets.
    Overlap,
    /// A step is at or past the track's length.
    PastLength,
}

/// What is done to one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Set,
    Clear,
    Mute,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrigEdit {
    set: StepSet,
    clear: StepSet,
    mute: StepSet,
}

impl TrigEdit {
    /// An edit of three step sets. `Overlap` when a step is in two.
    pub fn new(set: StepSet, clear: StepSet, mute: StepSet) -> Result<TrigEdit, Refusal> {
        let twice = set.and(&clear).or(&set.and(&mute)).or(&clear.and(&mute));
        if !twice.is_empty() {
            return Err(Refusal::Overlap);
        }
        Ok(TrigEdit { set, clear, mute })
    }

    /// The same from the 16-byte masks of the SDK (bit `s % 8` of byte `s / 8`).
    pub fn from_masks(
        set: [u8; MASK_BYTES],
        clear: [u8; MASK_BYTES],
        mute: [u8; MASK_BYTES],
    ) -> Result<TrigEdit, Refusal> {
        TrigEdit::new(
            StepSet::from_bytes(set),
            StepSet::from_bytes(clear),
            StepSet::from_bytes(mute),
        )
    }

    /// Kept for mantra's Freeze, its caller in the next PR (no caller in this one).
    /// Mute every step of the first `length` that `mask` rests, indexed as the step masks are (`step % list`, [`mask_bits::plays`]). A step with no trig, or muted already, drops out in [`TrigEdit::changing`].
    pub fn mute_rested(mask: &[u8; MASK_BYTES], list: u8, length: u32) -> TrigEdit {
        let mute = (0..length.min(STEPS))
            .filter(|&step| !mask_bits::plays(mask, list, step))
            .fold(StepSet::default(), StepSet::with);
        TrigEdit {
            set: StepSet::default(),
            clear: StepSet::default(),
            mute,
        }
    }

    /// `PastLength` when a step of the edit is at or past `length`.
    pub fn within(&self, length: u32) -> Result<(), Refusal> {
        if !self
            .set
            .or(&self.clear)
            .or(&self.mute)
            .without(&StepSet::below(length))
            .is_empty()
        {
            return Err(Refusal::PastLength);
        }
        Ok(())
    }

    /// The edit without the steps that would not change `now`: a set where a plain trig is (on a muted one it unmutes), a clear where none is, a mute where none is or where it is muted already.
    pub fn changing(&self, now: &TrackTrigs) -> TrigEdit {
        TrigEdit {
            set: self.set.without(&now.trigs().without(&now.muted())),
            clear: self.clear.and(&now.trigs()),
            mute: self.mute.and(&now.trigs()).without(&now.muted()),
        }
    }

    /// No step is left to change.
    pub fn is_empty(&self) -> bool {
        self.set.or(&self.clear).or(&self.mute).is_empty()
    }

    /// The steps to change, lowest first, each with what is done to it.
    pub fn ops(&self) -> impl Iterator<Item = (u32, Op)> {
        let edit = *self;
        (0..STEPS).filter_map(move |step| {
            let in_set = |set: StepSet| set.has(step);
            if in_set(edit.set) {
                Some((step, Op::Set))
            } else if in_set(edit.clear) {
                Some((step, Op::Clear))
            } else if in_set(edit.mute) {
                Some((step, Op::Mute))
            } else {
                None
            }
        })
    }
}

#[cfg(test)]
mod tests;
