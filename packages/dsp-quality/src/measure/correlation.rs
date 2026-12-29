//! How alike two channels are.

/// The normalised product of two channels: 1 equal, 0 unrelated, -1 inverted; `None` when a channel is silent.
pub fn correlation(left: &[f32], right: &[f32]) -> Option<f64> {
    let dot = |a: &[f32], b: &[f32]| -> f64 {
        a.iter()
            .zip(b)
            .map(|(&a, &b)| f64::from(a) * f64::from(b))
            .sum()
    };
    let energy = (dot(left, left) * dot(right, right)).sqrt();
    (energy > 1e-9).then(|| dot(left, right) / energy)
}
