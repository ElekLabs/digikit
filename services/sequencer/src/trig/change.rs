//! `Change`: stage 2 of the trig pipeline, where modules shape a trig that Silence let through (docs/plans/sequencer-change.md).
//!
//! M1 has the gate: `admit` drops a trig whose step the track's published mask rests (`StepMasks`). The edits (note, velocity, length) are M2 and need the built event.
use crate::shaping::step_masks::StepMasks;
use crate::trig::trig_build::TrigBuild;
use crate::trig::verdict::Verdict;
use dkrt_abi::core_api::CoreApi;

pub struct Change;

impl Change {
    /// `Play` when the step is in the mask in force for the trig's pass (or the track has no mask), else `Skip`. Runs in the interrupt: one masked read.
    pub fn admit<C: CoreApi>(core: &C, trig: &TrigBuild) -> Verdict {
        if StepMasks::admits(core, trig.track(), trig.step(), trig.pass()) {
            Verdict::Play
        } else {
            Verdict::Skip
        }
    }
}

#[cfg(test)]
mod tests;
