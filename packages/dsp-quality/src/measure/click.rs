//! A click: the largest single excursion of the residual.

use std::ops::Range;

use super::level::peak;

/// The largest residual amplitude in any of the stretches.
pub(super) fn loudest_click(residual: &[f32], stretches: &[Range<usize>]) -> f64 {
    stretches
        .iter()
        .map(|range| peak(&residual[range.clone()]))
        .fold(0.0, f64::max)
}
