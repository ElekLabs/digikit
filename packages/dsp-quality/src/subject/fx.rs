//! An effect module on the master-insert rig, fully wet unless its MIX knob is the one that moves.

use sharc_native::GenCore;

use super::{Drive, Feed, Kind, Knob, Stimulus, Subject};
use crate::{QualityModule, fx::FxRig, placement::FxBuild, source::core};

pub(crate) struct FxSubject {
    core: &'static GenCore,
    built: FxBuild,
    process: String,
    desc: String,
    /// The declared parameters, then MIX, which the runtime applies around every effect.
    knobs: Vec<Knob>,
}

impl FxSubject {
    pub(super) fn build_hash(module: &QualityModule, device: &str) -> Result<String, String> {
        Ok(FxBuild::load(module.root(), device, &module.sources(device)?)?.hash())
    }

    pub(crate) fn load(module: &QualityModule, device: &str) -> Result<Self, String> {
        let built = FxBuild::load(module.root(), device, &module.sources(device)?)?;
        let knob = |name: &str, lo: f64, hi: f64, default: f64, stepped: bool| Knob {
            name: name.into(),
            short: None,
            lo,
            hi,
            default,
            grid: (hi - lo) / 127.0,
            stepped,
            unit: 1.0,
            stock_tune: false,
        };
        let mut knobs: Vec<Knob> = module
            .knobs()?
            .iter()
            .map(|k| Knob {
                short: (!k.short.is_empty()).then(|| k.short.clone()),
                ..knob(
                    &k.name,
                    f64::from(k.min),
                    f64::from(k.max),
                    f64::from(k.default),
                    k.stepped,
                )
            })
            .collect();
        knobs.push(knob("MIX (runtime)", 0.0, 1.0, 1.0, false));
        Ok(Self {
            core: core(device)?,
            built,
            process: module.process(),
            desc: module.desc(),
            knobs,
        })
    }
}

impl Subject for FxSubject {
    fn kind(&self) -> Kind {
        Kind::Effect
    }

    fn knobs(&self) -> &[Knob] {
        &self.knobs
    }

    fn stimuli(&self) -> &[Stimulus] {
        &Stimulus::EFFECT
    }

    fn render(&self, stimulus: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String> {
        let mix_knob = self.knobs.len() - 1;
        let setting = |i: usize| {
            drive
                .settings
                .get(i)
                .copied()
                .unwrap_or(self.knobs[i].default) as f32
        };
        let mut params: Vec<f32> = (0..mix_knob).map(setting).collect();
        let mut rig = FxRig::open(
            self.core,
            &self.built,
            &self.process,
            &self.desc,
            &params,
            setting(mix_knob).to_bits(),
            false,
        )?;
        // as the fx service says it: the DSP's smoother gives a stepped knob each value at once
        rig.set_stepped(crate::fx::stepped_mask(
            self.knobs[..mix_knob].iter().map(|knob| knob.stepped),
        ))?;
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for k in 0..drive.blocks {
            if let Some((knob, value)) = drive.change(k) {
                if knob == mix_knob {
                    rig.set_mix((value as f32).to_bits())?;
                } else {
                    params[knob] = value as f32;
                    rig.set_params(&params)?;
                }
            }
            let sounding = drive.end.is_none_or(|end| k < end);
            let mut input = [0.0; 64];
            if sounding {
                for i in 0..32 {
                    let sample = stimulus.input(k * 32 + i);
                    if drive.feed != Feed::Right {
                        input[i] = sample;
                    }
                    if drive.feed != Feed::Left {
                        input[32 + i] = sample;
                    }
                }
            }
            let block = rig.block(&input)?;
            if let Some(why) = block.implicit_failure {
                return Err(format!("{} block {k}: {why}", self.process));
            }
            left.extend_from_slice(&block.master[..32]);
            right.extend_from_slice(&block.master[32..]);
        }
        Ok(vec![left, right])
    }
}
