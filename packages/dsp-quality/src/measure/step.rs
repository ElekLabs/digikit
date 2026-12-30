//! The largest jump between two samples.

use std::ops::Range;

/// The largest `|x[n] - x[n-1]|` for `n` in `range`; the sample before the signal is silence.
pub fn step(x: &[f32], range: Range<usize>) -> f64 {
    range
        .filter(|&n| n < x.len())
        .map(|n| f64::from((x[n] - if n == 0 { 0.0 } else { x[n - 1] }).abs()))
        .fold(0.0, f64::max)
}
