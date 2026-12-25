//! `TrigState`: what the trig interrupt and the pass clock share with the tasks, in one object. They read it while the owner is not entered, so it cannot be a field of the owner.
//!
//! Four tables, each behind its own masked section, never two nested. Only `TrackSkips` (the silence mask) and `TrackShaping` (owners, masks, clock) change them: each table's writing verbs are visible in its owner's folder
//! only. The one change made elsewhere is the interrupt's `StepMasks::admits`, which puts a waiting mask in force. The service file holds the one instance; a test makes its own.
use crate::shaping::pass_clock::PassClock;
use crate::shaping::step_masks::StepMasks;
use crate::shaping::track_owners::TrackOwners;
use crate::skipping::silence::Silence;

pub struct TrigState {
    silence: Silence,
    owners: TrackOwners,
    masks: StepMasks,
    clock: PassClock,
}

impl Default for TrigState {
    fn default() -> Self {
        Self::new()
    }
}

impl TrigState {
    /// Nothing silenced, owned, masked or watched.
    pub const fn new() -> TrigState {
        TrigState {
            silence: Silence::new(),
            owners: TrackOwners::new(),
            masks: StepMasks::new(),
            clock: PassClock::new(),
        }
    }

    pub fn silence(&self) -> &Silence {
        &self.silence
    }

    pub fn masks(&self) -> &StepMasks {
        &self.masks
    }

    pub(crate) fn owners(&self) -> &TrackOwners {
        &self.owners
    }

    pub(crate) fn clock(&self) -> &PassClock {
        &self.clock
    }
}

/// Where the file's one [`TrigState`] is. A type gives it, not an argument: the lifecycle calls of the owner (`start_in`, `detach`, `pre_tick`) have fixed arguments. The service file and the fakes of the tests implement it.
pub trait TrigStateHome {
    fn trig_state() -> &'static TrigState;
}

/// Each test thread has its own, so the tests of the owner run side by side.
#[cfg(test)]
impl TrigStateHome for crate::firmware::pass_counters::fake::FakePasses {
    fn trig_state() -> &'static TrigState {
        std::thread_local! {
            static STATE: &'static TrigState = std::boxed::Box::leak(std::boxed::Box::default());
        }
        STATE.with(|state| *state)
    }
}
