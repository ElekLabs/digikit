//! The DC offset of a signal.

/// The mean sample.
pub fn dc(x: &[f32]) -> f64 {
    x.iter().map(|&v| f64::from(v)).sum::<f64>() / x.len().max(1) as f64
}
