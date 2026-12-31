//! The conformance cases of one device for a machine.

use serde_json::Value;
use sharc_native::GenCore;

use super::{baseline::Baseline, placement::MachineBuild, spec::MachineSpec};
use crate::{
    QualityModule,
    progress::{Observer, Progress, Stage},
    source::core,
};

struct Profile {
    spec: MachineSpec,
    built: MachineBuild,
    core: &'static GenCore,
}

impl Profile {
    fn load(module: &QualityModule, device: &str) -> Result<Self, String> {
        let spec = MachineSpec::load(module.root(), module.dir(), module.id(), device)?
            .ok_or_else(|| format!("{} has no render entry for {device}.", module.id()))?;
        let built = MachineBuild::load(module.root(), &spec)?;
        Ok(Self {
            spec,
            built,
            core: core(device)?,
        })
    }
}

pub(crate) fn conformance(
    module: &QualityModule,
    device: &str,
    progress: &mut Observer<'_>,
) -> Result<Value, String> {
    let profile = Profile::load(module, device)?;
    let suite = Baseline::load(module.root())?.cases(&profile.spec)?;
    progress.emit(|| Progress::CaseList {
        section: Stage::Baseline,
        cases: suite.plans(&profile.spec.device).collect(),
    });
    suite.run(&profile.spec, &profile.built, profile.core, progress)
}
