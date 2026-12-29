//! What is left of a signal after its tones and their slow change are removed: the error of a linear prediction that is fitted
//! again every few milliseconds. A sine, its harmonics and a slow change of pitch, level or filter are predicted; a step is not.

/// Short against the 32-sample block of the DSP, so that steps that repeat every block cannot be learned as part of the tone.
const ORDER: usize = 16;
const FRAME: usize = 1024;
const HOP: usize = 512;
/// The fit stops when the error is this far under the frame's own power: further orders would fit rounding noise.
const EXHAUSTED: f64 = 1e-14;

/// The prediction error of `signal`, one value for each sample.
pub fn residual(signal: &[f32]) -> Vec<f32> {
    let x: Vec<f64> = signal.iter().map(|&v| f64::from(v)).collect();
    let mut out = vec![0.0; x.len()];
    for start in (0..x.len()).step_by(HOP) {
        let first = start
            .saturating_sub((FRAME - HOP) / 2)
            .min(x.len().saturating_sub(FRAME));
        let filter = burg(&x[first..(first + FRAME).min(x.len())]);
        let end = (start + HOP).min(x.len());
        // the first samples of a recording have no history to be predicted from
        for n in start.max(ORDER)..end {
            out[n] = filter
                .iter()
                .enumerate()
                .map(|(i, a)| a * x[n - i])
                .sum::<f64>() as f32;
        }
    }
    out
}

/// The prediction error filter of a frame by Burg's method (`[1, a1, ..]`).
fn burg(x: &[f64]) -> Vec<f64> {
    let mut filter = vec![1.0];
    let (mut forward, mut backward) = (x.to_vec(), x.to_vec());
    let energy: f64 = x.iter().map(|v| v * v).sum();
    for m in 0..ORDER.min(x.len().saturating_sub(1)) {
        let (mut num, mut den) = (0.0, 0.0);
        for n in m + 1..x.len() {
            num -= 2.0 * forward[n] * backward[n - 1];
            den += forward[n] * forward[n] + backward[n - 1] * backward[n - 1];
        }
        if den <= energy * EXHAUSTED {
            break;
        }
        let k = num / den;
        filter.push(0.0);
        let previous = filter.clone();
        for (i, a) in filter.iter_mut().enumerate() {
            *a += k * previous[m + 1 - i];
        }
        for n in (m + 1..x.len()).rev() {
            let (f, b) = (forward[n], backward[n - 1]);
            forward[n] = f + k * b;
            backward[n] = b + k * f;
        }
    }
    filter
}
