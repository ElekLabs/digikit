//! A module on a rig, as the baseline sees it: knobs, sounds, and a render from a fresh state.

mod drive;
mod fx;
mod knob;
mod machine;
mod stimulus;

use crate::{QualityModule, machine::spec::Voice};

pub(crate) use drive::{Drive, Feed};
pub(crate) use knob::Knob;
pub(crate) use stimulus::Stimulus;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Effect,
    Machine,
}

impl Kind {
    /// As a result names it.
    pub(crate) fn described(self) -> &'static str {
        match self {
            Self::Effect => "an effect",
            Self::Machine => "a machine",
        }
    }
}

pub(crate) trait Subject: Sync {
    fn kind(&self) -> Kind;
    fn knobs(&self) -> &[Knob];
    fn stimuli(&self) -> &[Stimulus];
    /// How a machine is played on this device.
    fn voice(&self) -> Option<Voice> {
        None
    }
    /// The instructions a block of one voice that a machine's manifest claims.
    fn voice_cost(&self) -> Option<u32> {
        None
    }
    /// A machine that plays samples of the pool.
    fn plays_samples(&self) -> bool {
        false
    }
    /// The output channels: left and right, or one for a machine that writes no right channel.
    fn render(&self, stimulus: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String>;
}

/// A hash of the SHARC code and data that the rig of `device` runs for the module.
pub(crate) fn build_hash(module: &QualityModule, device: &str) -> Result<String, String> {
    if module.is_machine() {
        machine::MachineSubject::build_hash(module, device)
    } else {
        fx::FxSubject::build_hash(module, device)
    }
}

/// The module on the rig of `device`.
pub(crate) fn load(module: &QualityModule, device: &str) -> Result<Box<dyn Subject>, String> {
    Ok(if module.is_machine() {
        Box::new(machine::MachineSubject::load(module, device)?)
    } else {
        Box::new(fx::FxSubject::load(module, device)?)
    })
}
