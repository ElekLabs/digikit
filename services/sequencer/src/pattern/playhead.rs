//! `Playhead`: the step a track plays now, as the step mask indexes it.
//!
//! The step comes from [`CurrentSteps`] (the firmware's counter), the length from [`TrackLength`], the stopped test from [`Transport`]. With a step list the counter runs past the list's count, so the
//! position is the counter modulo the pass length, the same reduction the firmware's builder and [`crate::shaping::step_masks::StepMasks`] make. A stopped transport has no position: the next start plays step 0 of
//! the first pass. A paused one keeps the step it stands on.
use crate::firmware::current_steps::CurrentSteps;
use crate::firmware::transport::Transport;
use crate::pattern::fields::PatternFields;
use crate::pattern::track_length::TrackLength;
use core::marker::PhantomData;
use dkrt_abi::provider::Status;
use dkrt_sdk::proto::E_STATE;

pub struct Playhead<F: PatternFields, S: CurrentSteps, X: Transport>(PhantomData<(F, S, X)>);

impl<F: PatternFields, S: CurrentSteps, X: Transport> Playhead<F, S, X> {
    /// The position of `track`, 0 to its length - 1. `E_STATE` while the transport is stopped, and the errors of [`TrackLength::of`] otherwise.
    pub fn of(track: u32) -> Result<u32, Status> {
        if X::stopped() {
            return Err(E_STATE);
        }
        let length = TrackLength::<F>::of(track)?;
        Ok(S::step(track)? % length)
    }
}

#[cfg(test)]
mod tests;
