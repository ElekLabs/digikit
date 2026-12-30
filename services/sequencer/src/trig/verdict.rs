//! `Verdict`: the trig pipeline's answer for one trig, and the relay action it stands for.
use crate::trig::trig_build::TrigBuild;
use dkrt_abi::site_frame::Action;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// The trig goes on to the stock builder.
    Play,
    /// The trig is dropped.
    Skip,
}

impl Verdict {
    /// The relay action at the builder call: `Play` runs the stock builder, `Skip` consumes the call with the builder's "no event" (the stock code drops the trig).
    pub fn action(self) -> Action {
        match self {
            Verdict::Play => Action::Continue,
            Verdict::Skip => Action::Consumed(TrigBuild::NO_EVENT),
        }
    }
}

#[cfg(test)]
mod tests;
