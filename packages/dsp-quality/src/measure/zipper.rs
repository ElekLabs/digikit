//! Zipper noise: a residual that stays up while the knob moves. The middle window decides, so that one click does not count.

use std::ops::Range;

use super::level::rms;

/// 20 ms at 48 kHz: longer than the step interval of a knob turned over its range in two seconds.
const WINDOW: usize = 960;

/// The median residual RMS over the windows of a stretch, of the roughest stretch.
pub(super) fn roughest_median(residual: &[f32], stretches: &[Range<usize>]) -> f64 {
    stretches
        .iter()
        .map(|range| {
            let part = &residual[range.clone()];
            let mut windows: Vec<f64> = part
                .chunks(WINDOW.min(part.len().max(1)))
                .map(rms)
                .collect();
            // a short last window says less than a whole one
            if windows.len() > 1 && !part.len().is_multiple_of(WINDOW) {
                windows.pop();
            }
            windows.sort_by(f64::total_cmp);
            windows.get(windows.len() / 2).copied().unwrap_or(0.0)
        })
        .fold(0.0, f64::max)
}
