//! Amplitudes and their level in dB.

/// The lowest level reported: what lies under it is not heard beside the signal.
pub const FLOOR_DB: f64 = -100.0;

/// The level of an amplitude ratio, not under [`FLOOR_DB`].
pub fn db(ratio: f64) -> f64 {
    (20.0 * ratio.log10()).max(FLOOR_DB)
}

pub fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// The largest absolute sample; NaN when the samples hold one.
pub fn peak(x: &[f32]) -> f64 {
    x.iter().fold(0.0, |top, &v| {
        let v = f64::from(v).abs();
        if v.is_nan() || v > top { v } else { top }
    })
}
