//! Tone measurements used by effect checks.

use super::{Check, Trace, number, slice_index};
use crate::cases::FS;
use serde_json::{Value, json};
use std::f64::consts::TAU;

impl Check {
    pub(super) fn tone(
        &self,
        trace: &Trace,
        observed: &mut Value,
    ) -> Result<Option<String>, String> {
        let samples: Vec<_> = self.samples(&trace.output, self.blocks).collect();
        let skip = self.skip_blocks.unwrap_or(0).saturating_mul(32);
        let samples = &samples[slice_index(skip, samples.len())..];
        let freq = number(self.freq, "freq")?;
        // The initial skip moves the measurement window. Its phase origin stays at zero.
        let (amplitude, _) = project_tone(samples, freq, 0.0);
        *observed = json!({ "amplitude": amplitude });
        let want = number(self.amp, "amp")?;
        let tol = number(self.tol, "tol")?;
        if (amplitude - want).abs() > tol {
            return Ok(Some(format!(
                "the tone at {freq} Hz has amplitude {amplitude}, wanted {want} (tolerance {tol})"
            )));
        }
        if let Some(freq) = self.image_freq {
            let (image, _) = project_tone(samples, freq, 0.0);
            let db = 20.0 * (amplitude / image).log10();
            observed["imageAmplitude"] = json!(image);
            observed["imageDbDown"] = json!(db);
            let min = number(self.image_db_min, "image_db_min")?;
            if db < min {
                return Ok(Some(format!(
                    "the image at {freq} Hz is only {db:.1} dB down (wanted {min})"
                )));
            }
        }
        Ok(None)
    }

    pub(super) fn tone_stable(
        &self,
        trace: &Trace,
        observed: &mut Value,
        expected: &mut Value,
    ) -> Result<Option<String>, String> {
        let windows = self.windows.unwrap_or(8);
        let len = self.window_blocks.unwrap_or(400);
        let samples: Vec<_> = self.samples(&trace.output, None).collect();
        let total = (samples.len() / 32) as f64;
        if total < len as f64 {
            return Ok(Some(format!(
                "the run has {total} blocks, fewer than one window of {len}"
            )));
        }
        let mut first_amp = f64::NAN;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut phases = Vec::new();
        for i in 0..windows {
            let block = js_round(i as f64 * (total - len as f64) / (windows as f64 - 1.0));
            let first = block * 32.0;
            let from = slice_index(first as i64, samples.len());
            let to = slice_index(((block + len as f64) * 32.0) as i64, samples.len());
            let (amp, phase) = project_tone(
                &samples[from..to.max(from)],
                number(self.freq, "freq")?,
                first,
            );
            if i == 0 {
                first_amp = amp;
                observed["amplitude"] = json!(amp);
            }
            if amp.is_nan() {
                lo = amp;
                hi = amp;
            } else if !lo.is_nan() {
                lo = lo.min(amp);
                hi = hi.max(amp);
            }
            phases.push(phase);
        }
        let spread = hi - lo;
        observed["amplitudeSpread"] = json!(spread);
        expected["windows"] = json!(windows);
        expected["window_blocks"] = json!(len);
        let spread_limit = number(self.amp_spread, "amp_spread")?;
        if spread >= spread_limit {
            return Ok(Some(format!(
                "the amplitude moves by {spread} over the run (limit {spread_limit})"
            )));
        }
        let want = number(self.amp, "amp")?;
        if (first_amp - want).abs() >= number(self.tol, "tol")? {
            return Ok(Some(format!(
                "the tone has amplitude {first_amp}, wanted {want}"
            )));
        }
        let drift = phase_drift(&phases);
        observed["phaseDriftRadians"] = json!(drift);
        let limit = number(self.phase_drift, "phase_drift")?;
        Ok(if drift < limit {
            None
        } else {
            Some(format!(
                "the phase drifts by {drift} rad over the run (limit {limit})"
            ))
        })
    }

    pub(super) fn tone_fit(
        &self,
        trace: &Trace,
        observed: &mut Value,
    ) -> Result<Option<String>, String> {
        let freq = number(self.freq, "freq")?;
        // a tone and its image are fitted together: by itself the image would take up some of the tone
        let samples = self.samples(&trace.output, self.blocks);
        let freqs: Vec<f64> = [Some(freq), self.image_freq]
            .into_iter()
            .flatten()
            .collect();
        let found = fit(samples, &freqs, self.blocks);
        let amp = found[0];
        *observed = json!({ "amplitude": amp });
        let want = number(self.amp, "amp")?;
        let tol = number(self.tol, "tol")?;
        if (amp - want).abs() > tol || amp.is_nan() {
            return Ok(Some(format!(
                "the fitted amplitude at {freq} Hz is {amp}, wanted {want} (tolerance {tol})"
            )));
        }
        let Some(image_freq) = self.image_freq else {
            return Ok(None);
        };
        let image = found[1];
        let db = 20.0 * (amp / image).log10();
        observed["imageAmplitude"] = json!(image);
        observed["imageDbDown"] = json!(db);
        let min = number(self.image_db_min, "image_db_min")?;
        Ok((db < min).then(|| {
            format!("the image at {image_freq} Hz is only {db:.1} dB down (wanted {min})")
        }))
    }
}

/// The amplitudes of sines of `freqs`, fitted together by least squares to samples that start at `blocks`.
fn fit(samples: impl Iterator<Item = f32>, freqs: &[f64], blocks: Option<[i64; 2]>) -> Vec<f64> {
    let first = blocks.map_or(0.0, |[first, _]| first as f64 * 32.0);
    let n = 2 * freqs.len();
    // the normal equations, with the right side as the last column
    let mut rows = vec![vec![0.0; n + 1]; n];
    let mut basis = vec![0.0; n];
    for (i, v) in samples.map(f64::from).enumerate() {
        for (pair, freq) in basis.as_chunks_mut::<2>().0.iter_mut().zip(freqs) {
            let (s, c) = (TAU * freq / FS * (first + i as f64)).sin_cos();
            pair[0] = s;
            pair[1] = c;
        }
        for (row, &b) in rows.iter_mut().zip(&basis) {
            for (cell, &other) in row.iter_mut().zip(&basis) {
                *cell += b * other;
            }
            row[n] += b * v;
        }
    }
    let solved = solve(rows);
    solved
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[sine, cosine]| sine.hypot(cosine))
        .collect()
}

/// Gauss elimination with the largest pivot first; a system with no one solution gives values that are not finite.
fn solve(mut rows: Vec<Vec<f64>>) -> Vec<f64> {
    let n = rows.len();
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|&a, &b| rows[a][column].abs().total_cmp(&rows[b][column].abs()))
            .unwrap_or(column);
        rows.swap(column, pivot);
        let top = rows[column].clone();
        for (index, row) in rows.iter_mut().enumerate() {
            if index != column {
                let factor = row[column] / top[column];
                for (cell, &from) in row.iter_mut().zip(&top) {
                    *cell -= factor * from;
                }
            }
        }
    }
    (0..n).map(|i| rows[i][n] / rows[i][i]).collect()
}

/// Hann-windowed projection at one exact frequency, with phase relative to the full signal.
fn project_tone(samples: &[f32], freq: f64, first: f64) -> (f64, f64) {
    let (mut re, mut im, mut weights) = (0.0, 0.0, 0.0);
    for (i, &sample) in samples.iter().enumerate() {
        let weight = if samples.len() == 1 {
            1.0
        } else {
            0.5 - 0.5 * (TAU * i as f64 / (samples.len() - 1) as f64).cos()
        };
        let angle = -TAU * freq * (first + i as f64) / FS;
        re += weight * f64::from(sample) * angle.cos();
        im += weight * f64::from(sample) * angle.sin();
        weights += weight;
    }
    (2.0 * re.hypot(im) / weights, im.atan2(re))
}

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn phase_drift(phases: &[f64]) -> f64 {
    let mut prev = phases.first().copied().unwrap_or(f64::NAN);
    let (mut offset, mut worst) = (0.0_f64, 0.0_f64);
    for &phase in phases {
        let delta = phase - prev;
        offset += delta - TAU * js_round(delta / TAU);
        prev = phase;
        if offset.is_nan() {
            return f64::NAN;
        }
        worst = worst.max(offset.abs());
    }
    worst
}
