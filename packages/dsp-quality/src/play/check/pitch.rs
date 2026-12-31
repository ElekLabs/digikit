//! The pitch of a window of one channel, by its upward zero crossings.

use super::{Check, Trace, number};
use crate::{
    play::FS,
    spectrum::{Complex64, fft, hann, ifft},
};
use serde_json::{Value, json};

impl Check {
    pub(super) fn pitch(
        &self,
        trace: &Trace,
        observed: &mut Value,
        expected: &mut Value,
    ) -> Result<Option<String>, String> {
        let want = match self.expect {
            Some(hz) => hz,
            None => 440.0 * 2_f64.powf((number(self.note, "note")? - 69.0) / 12.0),
        };
        let skip = (self.skip_periods.unwrap_or(0.0) * FS / want).floor() as usize;
        let limit = self.cents.unwrap_or(1.0);
        // a tone with harmonics is filtered around its first partial before the count
        let filtered = self.skip_periods.is_some();
        expected["hz"] = json!(want);
        expected["cents"] = json!(limit);
        let samples: Vec<_> = self
            .samples(&trace.output, self.blocks)
            .skip(skip)
            .map(f64::from)
            .collect();
        let got = if filtered {
            bandpass(&samples, want)?
        } else {
            crossings(&samples)?
        };
        let cents = 1200.0 * (got / want).log2();
        *observed = json!({ "hz": got, "cents": cents, "skippedSamples": skip });
        Ok((cents.abs() >= limit || cents.is_nan())
            .then(|| format!("pitch {got} Hz is {cents:.3} cents from {want} Hz (limit {limit})")))
    }
}

fn upward(x: &[f64]) -> Vec<f64> {
    x.windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(i, pair)| i as f64 - pair[0] / (pair[1] - pair[0]))
        .collect()
}

fn crossings(samples: &[f64]) -> Result<f64, String> {
    let t = upward(samples);
    if t.len() < 3 {
        return Err("fewer than two periods".into());
    }
    Ok(FS * (t.len() - 1) as f64 / (t[t.len() - 1] - t[0]))
}

fn bandpass(samples: &[f64], guess: f64) -> Result<f64, String> {
    let n = samples.len();
    let mut bins: Vec<_> = samples
        .iter()
        .zip(hann(n))
        .map(|(&v, w)| Complex64::from(v * w))
        .collect();
    fft(&mut bins);
    for (k, bin) in bins.iter_mut().enumerate() {
        let hz = k.min(n - k) as f64 * FS / n as f64;
        if !(hz >= 0.7 * guess && hz <= 1.3 * guess) {
            *bin = Complex64::ZERO;
        }
    }
    ifft(&mut bins);
    let trimmed: Vec<_> = bins[n / 10..n - n / 10]
        .iter()
        .map(|bin| bin.re / n as f64)
        .collect();
    let t = upward(&trimmed);
    if t.len() < 3 {
        return Err("fewer than two periods in the band".into());
    }
    let mk = (t.len() - 1) as f64 / 2.0;
    let mt = t.iter().sum::<f64>() / t.len() as f64;
    let (mut num, mut den) = (0.0, 0.0);
    for (k, v) in t.into_iter().enumerate() {
        let index = k as f64 - mk;
        num += index * (v - mt);
        den += index * index;
    }
    Ok(FS / (num / den))
}
