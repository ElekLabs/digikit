//! `TrigPipeline`: runs one trig through the stages in their fixed order (docs/plans/sequencer.md section 2): Silence, then Change. A new stage is added when it has a user.
//!
//! `run` is an associated function over the statics the stages read, not a method of the owner: the interrupt that calls it may not enter the owner (its busy state is a task rule).
//! Silence drops the trigs of the skipped tracks. Change is the gate of trig shaping (docs/plans/sequencer-change.md): it drops a trig whose step the mask in force for the trig's pass rests. Each is one masked read.
use crate::shaping::step_masks::StepMasks;
use crate::skipping::silence::Silence;
use crate::trig::trig_build::TrigBuild;
use crate::trig::verdict::Verdict;
use dkrt_abi::core_api::CoreApi;

pub struct TrigPipeline;

impl TrigPipeline {
    /// The verdict for `trig`: `Skip` when a stage drops it, else `Play`.
    pub fn run<C: CoreApi>(core: &C, trig: &TrigBuild) -> Verdict {
        if Silence::admits(core, trig.track())
            && StepMasks::admits(core, trig.track(), trig.step(), trig.pass())
        {
            Verdict::Play
        } else {
            Verdict::Skip
        }
    }
}

#[cfg(test)]
mod tests;
