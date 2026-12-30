//! Safe: the shared conformance cases of one device, as `dsp-quality` runs them.

use serde_json::Value;

use crate::{
    QualityModule, baseline,
    control::{Control, Steps},
    machine,
    placement::FxBuild,
    progress::{Observer, Progress},
    source::core,
};

pub(super) fn run(
    module: &QualityModule,
    device: &str,
    control: &Control,
) -> Result<Value, String> {
    let mut steps: Option<Steps> = None;
    let mut sink = |event| match event {
        Progress::CaseList { cases, .. } => {
            steps = Some(control.stage(module.id(), device, "Conformance", cases.len()));
        }
        Progress::CaseFinished { .. } => {
            if let Some(steps) = &steps {
                steps.finished_one();
            }
        }
        _ => {}
    };
    let mut observer = Observer::new(Some(&mut sink));
    if module.is_machine() {
        machine::report::conformance(module, device, &mut observer)
    } else {
        let built = FxBuild::load(module.root(), device, &module.sources(device)?)?;
        baseline::run(&built, core(device)?, module, device, &mut observer)
    }
}
