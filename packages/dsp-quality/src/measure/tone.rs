//! The power spectrum of a stretch, split into tones and the rest (THD+N and aliasing, 0 to 24 kHz, unweighted).

use crate::spectrum::fft;

const SIZE: usize = 32_768;
/// Bins on each side that belong to a tone under the window (the main lobe of the window is 4 bins on each side).
const LOBE: usize = 6;
/// A 4-term Blackman-Harris window: side lobes under -92 dB.
const WINDOW: [f64; 4] = [0.358_75, 0.488_29, 0.141_28, 0.011_68];

pub struct Spectrum {
    power: Vec<f64>,
}

impl Spectrum {
    /// Of the first 0.68 s of `x`; `None` when `x` is shorter or silent.
    pub fn of(x: &[f32]) -> Option<Self> {
        let part = x.get(..SIZE)?;
        let real: Vec<f64> = part
            .iter()
            .enumerate()
            .map(|(n, &v)| {
                let t = std::f64::consts::TAU * n as f64 / (SIZE - 1) as f64;
                let w = WINDOW[0] - WINDOW[1] * t.cos() + WINDOW[2] * (2.0 * t).cos()
                    - WINDOW[3] * (3.0 * t).cos();
                w * f64::from(v)
            })
            .collect();
        let (r, i) = fft(&real, &vec![0.0; SIZE], false);
        let mut power: Vec<f64> = r
            .iter()
            .zip(i)
            .take(SIZE / 2)
            .map(|(r, i)| r * r + i * i)
            .collect();
        // DC is measured apart
        power[..LOBE].fill(0.0);
        (power.iter().sum::<f64>() > 1e-9).then_some(Self { power })
    }

    fn hz(bin: f64) -> f64 {
        bin * 48_000.0 / SIZE as f64
    }

    /// The frequency of the strongest tone.
    pub fn strongest(&self) -> f64 {
        let top = (LOBE..self.power.len() - 1)
            .max_by(|&a, &b| self.power[a].total_cmp(&self.power[b]))
            .unwrap_or(LOBE);
        let [a, b, c] = [top - 1, top, top + 1].map(|i| self.power[i].max(1e-30).ln());
        let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
        Self::hz(top as f64 + if shift.is_finite() { shift } else { 0.0 })
    }

    /// The level in dB of all that is not within a lobe of one of `tones`, against the whole.
    fn outside(&self, tones: impl Iterator<Item = f64>) -> f64 {
        let mut held = self.power.clone();
        for hz in tones {
            let bin = (hz * SIZE as f64 / 48_000.0).round() as usize;
            let from = bin.saturating_sub(LOBE).min(held.len());
            held[from..(bin + LOBE + 1).min(self.power.len())].fill(0.0);
        }
        let ratio = held.iter().sum::<f64>() / self.power.iter().sum::<f64>();
        (10.0 * ratio.log10()).max(super::level::FLOOR_DB)
    }

    /// THD+N: all but the strongest tone.
    pub fn thd_n_db(&self) -> f64 {
        self.outside(std::iter::once(self.strongest()))
    }

    /// All that is no harmonic of `fundamental`: aliases, other tones and noise.
    pub fn inharmonic_db(&self, fundamental: f64) -> f64 {
        let count = (24_000.0 / fundamental.max(20.0)) as usize;
        self.outside((1..=count).map(|k| k as f64 * fundamental))
    }
}
