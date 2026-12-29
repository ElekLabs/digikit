//! A machine module on the voice rig.

use sharc_native::GenCore;

use super::{
    knob::Knob,
    stimulus::Stimulus,
    subject::{Drive, Subject},
};
use crate::{
    QualityModule,
    machine::{MachineRig, placement::MachineBuild, sine_sample, spec::MachineSpec},
    source::core,
};

const VELOCITY: u32 = 100;
const SAMPLE_NOTE: f64 = 60.0;

pub(super) struct MachineSubject {
    core: &'static GenCore,
    spec: MachineSpec,
    built: MachineBuild,
    knobs: Vec<Knob>,
}

impl MachineSubject {
    pub(super) fn load(module: &QualityModule, device: &str) -> Result<Self, String> {
        let spec = MachineSpec::load(module.root(), module.dir(), module.id(), device)?
            .ok_or_else(|| format!("{} has no render entry for {device}.", module.id()))?;
        let built = MachineBuild::load(module.root(), &spec)?;
        let knobs = spec
            .params
            .iter()
            .map(|p| {
                let (lo, hi) = (f64::from(p.lo), f64::from(p.hi));
                Knob {
                    // the stock TUNE that a sample-playing adapter reads is no knob of the module
                    name: if p.stock {
                        format!("{} (stock)", p.id)
                    } else {
                        p.id.clone()
                    },
                    lo,
                    hi,
                    default: f64::from(p.default),
                    grid: 256.0,
                    stepped: Knob::chooses(p.latched_word.is_some(), lo, hi, 256.0),
                }
            })
            .collect();
        Ok(Self {
            core: core(device)?,
            spec,
            built,
            knobs,
        })
    }
}

impl Subject for MachineSubject {
    fn knobs(&self) -> &[Knob] {
        &self.knobs
    }

    fn stimuli(&self) -> &[Stimulus] {
        if self.spec.sample_records.is_some() {
            &Stimulus::SAMPLER
        } else {
            &Stimulus::MACHINE
        }
    }

    fn render(&self, stimulus: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String> {
        let mut rig = MachineRig::open(self.core, &self.spec, &self.built, 0, None)?;
        let note = match stimulus {
            Stimulus::Note(note) => f64::from(note),
            _ => SAMPLE_NOTE,
        };
        if let (Stimulus::SineSample(hz), Some(symbol)) = (stimulus, &self.spec.sample_records) {
            sine_sample(&mut rig, &self.built, symbol, hz)?;
        }
        rig.set_note(note, VELOCITY);
        let mut out = Vec::with_capacity(drive.blocks * 32);
        for k in 0..drive.blocks {
            if let Some((knob, value)) = drive.change(k) {
                rig.set_param(&self.spec.params[knob].id, value as u32)?;
            }
            if drive.triggers.contains(&k) {
                rig.trigger();
            }
            if drive.end == Some(k) {
                rig.release();
            }
            let block = rig.block(false, &[])?;
            if let Some(why) = block.implicit_failure {
                return Err(format!("{} block {k}: {why}", self.spec.module));
            }
            out.extend_from_slice(&block.samples);
        }
        Ok(vec![out])
    }
}
