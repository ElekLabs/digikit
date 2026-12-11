//! `TrigPipeline`: runs one trig through the stages in their fixed order (docs/plans/sequencer.md section 2): Silence, Change, Repeat, Create.
//!
//! `run` is an associated function over the statics the stages read, not a method of the owner: the interrupt that calls it may not enter the owner (its busy state is a task rule).
//! Silence is built. Change, Repeat and Create are empty stages: each answers `Play`, so the trig goes on as it came, until they hold code (they need a builder-exit site, the
//! schedule site and event emission, and run in callback order).
use crate::silence::Silence;
use crate::trig_build::TrigBuild;
use crate::verdict::Verdict;
use dkrt_abi::core_api::CoreApi;

pub struct TrigPipeline;

impl TrigPipeline {
    /// The verdict for `trig`: `Skip` when any stage drops it, else `Play`.
    pub fn run<C: CoreApi>(core: &C, trig: &TrigBuild) -> Verdict {
        if Self::silence(core, trig) == Verdict::Skip {
            return Verdict::Skip;
        }
        for stage in [Change::apply, Repeat::apply, Create::apply] {
            if stage(trig) == Verdict::Skip {
                return Verdict::Skip;
            }
        }
        Verdict::Play
    }

    fn silence<C: CoreApi>(core: &C, trig: &TrigBuild) -> Verdict {
        if Silence::admits(core, trig.track()) {
            Verdict::Play
        } else {
            Verdict::Skip
        }
    }
}

/// Stage 2: modules edit the trig (note, velocity, length), in callback order. Empty.
struct Change;

impl Change {
    fn apply(_trig: &TrigBuild) -> Verdict {
        Verdict::Play
    }
}

/// Stage 3: ratchets and timing, in callback order. Empty.
struct Repeat;

impl Repeat {
    fn apply(_trig: &TrigBuild) -> Verdict {
        Verdict::Play
    }
}

/// Stage 4: generators emit trigs on the tracks they own. Empty.
struct Create;

impl Create {
    fn apply(_trig: &TrigBuild) -> Verdict {
        Verdict::Play
    }
}

#[cfg(test)]
mod tests;
