//! A machine module on the voice rig.

use sharc_native::GenCore;

use super::{Drive, Kind, Knob, Stimulus, Subject};
use crate::{
    QualityModule,
    machine::{
        MachineRig,
        placement::MachineBuild,
        sine_sample,
        spec::{MachineSpec, Voice},
    },
    source::core,
};

const VELOCITY: u32 = 100;
const SAMPLE_NOTE: f64 = 60.0;

pub(crate) struct MachineSubject {
    core: &'static GenCore,
    spec: MachineSpec,
    built: MachineBuild,
    knobs: Vec<Knob>,
}

/// The module on `device`, as the rig assembles it.
fn build(module: &QualityModule, device: &str) -> Result<(MachineSpec, MachineBuild), String> {
    let spec = MachineSpec::load(module.root(), module.dir(), module.id(), device)?
        .ok_or_else(|| format!("{} has no render entry for {device}.", module.id()))?;
    let built = MachineBuild::load(module.root(), &spec)?;
    Ok((spec, built))
}

impl MachineSubject {
    pub(super) fn build_hash(module: &QualityModule, device: &str) -> Result<String, String> {
        Ok(build(module, device)?.1.hash().into())
    }

    pub(crate) fn load(module: &QualityModule, device: &str) -> Result<Self, String> {
        let (spec, built) = build(module, device)?;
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
                    short: None,
                    lo,
                    hi,
                    default: f64::from(p.default),
                    grid: 256.0,
                    stepped: Knob::chooses(p.latched_word.is_some(), lo, hi, 256.0),
                    unit: 256.0,
                    stock_tune: p.stock || p.voice_knob.is_some(),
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
    fn kind(&self) -> Kind {
        Kind::Machine
    }

    fn knobs(&self) -> &[Knob] {
        &self.knobs
    }

    fn voice(&self) -> Option<Voice> {
        Some(self.spec.layout.voice())
    }

    fn voice_cost(&self) -> Option<u32> {
        self.spec.voice_cost
    }

    fn plays_samples(&self) -> bool {
        self.spec.sample_records.is_some()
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
        for (knob, &value) in drive.settings.iter().enumerate() {
            rig.set_param(&self.spec.params[knob].id, value as u32)?;
        }
        let right = rig.right_output();
        let (mut left, mut other) = (Vec::new(), Vec::new());
        let (mut struck, mut stereo) = (0, false);
        for k in 0..drive.blocks {
            if let Some((knob, value)) = drive.change(k) {
                rig.set_param(&self.spec.params[knob].id, value as u32)?;
            }
            if drive.triggers.contains(&k) {
                if let Some(&next) = drive.notes.get(struck % drive.notes.len().max(1)) {
                    rig.set_note(f64::from(next), VELOCITY);
                }
                struck += 1;
                rig.trigger();
            }
            let next_note = drive.gate && drive.triggers.binary_search(&(k + 2)).is_ok();
            if drive.end == Some(k) || next_note {
                rig.release();
            }
            // a voice that writes no right channel leaves these words as they are set here
            for i in 0..32 {
                if let Some(address) = right {
                    rig.poke(address / 4 + i, u32::MAX);
                }
            }
            let extra: Vec<(u32, u32)> = right.map(|a| (a, 32)).into_iter().collect();
            let block = rig.block(false, &extra)?;
            if let Some(why) = block.implicit_failure {
                return Err(format!("{} block {k}: {why}", self.spec.module));
            }
            left.extend_from_slice(&block.samples);
            for i in 0..32 {
                let word = block
                    .extra
                    .first()
                    .and_then(|words| words.get(i).copied().flatten())
                    .filter(|&word| word != u32::MAX);
                stereo |= word.is_some();
                other.push(word.map_or(0.0, f32::from_bits));
            }
        }
        Ok(if stereo {
            vec![left, other]
        } else {
            vec![left]
        })
    }
}
