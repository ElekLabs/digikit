//! A play of an effect through its adapter.

use std::path::Path;

use sharc_native::GenCore;

use super::{Trace, input::Source};
use crate::{QualityModule, fx::FxRig, placement::FxBuild, plan::PlayCase};

pub(super) fn render(
    case: &PlayCase,
    dir: &Path,
    built: &FxBuild,
    core: &'static GenCore,
    module: &QualityModule,
) -> Result<Trace, String> {
    let mut source = Source::open(&case.play, dir)?;
    let first = case.steps.first().ok_or("the case has no steps")?;
    // a case that sets a mix looks at the output after it
    let master = case.steps.iter().any(|step| step.mix.is_some());
    let mut rig = FxRig::open(
        core,
        built,
        &module.process(),
        &module.desc(),
        &first.values,
        first.mix.unwrap_or(1.0).to_bits(),
        true,
    )?;
    rig.set_stepped(module.stepped_mask()?)?;
    let mut trace = Trace::default();
    // The values of a case reach the module at once: a jump follows each write after the first block, which jumps by
    // itself. The smoother has its own contract test (runtime/platform/fx/tests).
    for (si, step) in case.steps.iter().enumerate() {
        rig.set_params(&step.values)?;
        if let Some(mix) = step.mix {
            rig.set_mix(mix.to_bits())?;
        }
        if si > 0 {
            rig.jump()?;
        }
        for n in 0..step.blocks {
            if let Some(each) = &step.each {
                let mut values = step.values.clone();
                *values
                    .get_mut(each.index)
                    .ok_or("each names no parameter")? = *each
                    .values
                    .get(n)
                    .ok_or("a step has no value for each block")?;
                rig.set_params(&values)?;
                rig.jump()?;
            }
            let k = trace.output.len();
            let input = source.block(k)?;
            let block = rig.block(&input)?;
            trace.input.push(input);
            trace
                .output
                .push(if master { block.master } else { block.scratch });
            if trace.implicit_failure.is_none() {
                trace.implicit_failure = block
                    .implicit_failure
                    .map(|why| format!("block {k}: {why}"));
            }
            trace.instructions.push(block.instructions);
        }
    }
    Ok(trace)
}
