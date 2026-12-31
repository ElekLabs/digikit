//! Integrated loudness (ITU-R BS.1770, EBU R128, `ebur128`): K-weighted, gated blocks of 400 ms.

use ebur128::{EbuR128, Mode};

use crate::audio::RATE;

/// LUFS of the channels (left and right, or one, which counts once). `None` when there is no value to give: every block is
/// under the gate, the signal is under 400 ms or a sample is not finite.
pub fn loudness(channels: &[Vec<f32>]) -> Option<f64> {
    let length = channels.iter().map(Vec::len).min()?;
    let parts: Vec<&[f32]> = channels.iter().map(|c| &c[..length]).collect();
    if parts.iter().any(|c| c.iter().any(|v| !v.is_finite())) {
        return None;
    }
    let mut meter = EbuR128::new(parts.len() as u32, RATE, Mode::I).ok()?;
    meter.add_frames_planar_f32(&parts).ok()?;
    meter.loudness_global().ok().filter(|l| l.is_finite())
}
