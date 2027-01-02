//! How a knob value reaches the DSP word.

use serde::Serialize;

use crate::subject::{Kind, Knob};

/// The one-pole filter of the ColdFire over every word of a machine, per 32-sample block: `s' = 0.97 s + 0.03 (x << 16)`, with the
/// firmware's 16-bit coefficients (docs/findings/04 "The smoother", docs/findings/53).
const KEEP: i64 = 0x7c29;
const TAKE: i64 = 0x03d7;
/// Effect knobs and MIX are sent from the UI loop (services/fx/src/knobs/tick.rs) and smoothed in the DSP, which the rig runs. The
/// rate on a device is not measured for a knob turn; 30 Hz is the lowest UI loop rate measured (docs/findings/43).
const EFFECT_UPDATE_BLOCKS: usize = 50;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub enum ParameterPath {
    /// As a device does it, as far as it is known.
    #[default]
    Device,
    /// The knob value written to the DSP in the block in which it changes.
    Raw,
}

impl ParameterPath {
    /// The DSP word of each block, for the knob at `set` in each block.
    pub(crate) fn dsp_values(self, kind: Kind, knob: &Knob, set: &[f64]) -> Vec<f64> {
        match (self, kind) {
            (Self::Raw, _) => set.to_vec(),
            (Self::Device, Kind::Effect) => (0..set.len())
                .map(|k| set[k - k % EFFECT_UPDATE_BLOCKS])
                .collect(),
            (Self::Device, Kind::Machine) => {
                let fixed = |x: f64| (x as i64) << 16;
                let mut state = set.first().map_or(0, |&x| fixed(x));
                set.iter()
                    .map(|&x| {
                        state = (state * KEEP + fixed(x) * TAKE) >> 15;
                        ((state >> 16) as f64).clamp(knob.lo, knob.hi)
                    })
                    .collect()
            }
        }
    }

    /// What a finding on this path holds for.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Device => "device path",
            Self::Raw => "rig only",
        }
    }
}
