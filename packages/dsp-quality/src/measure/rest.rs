//! The health of an output at rest: level, clipping, DC, and what stays after the input has ended.

use serde::Serialize;

use super::level::{db, peak, rms};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct AtRest {
    /// RMS while the input sounds, dBFS.
    pub level_dbfs: f64,
    pub peak_dbfs: f64,
    /// Samples at or above full scale.
    pub clipped: usize,
    /// The mean of the output against its RMS.
    pub dc_db: f64,
    /// RMS of the last 200 ms after the input ended, dBFS.
    pub tail_dbfs: f64,
}

const LAST: usize = 9600;

/// `sounding`: the output while the input plays; `after`: the output after it ended (a release or silence).
pub fn at_rest(sounding: &[f32], after: &[f32]) -> AtRest {
    let level = rms(sounding);
    let mean = sounding.iter().map(|&v| f64::from(v)).sum::<f64>() / sounding.len().max(1) as f64;
    let top = peak(sounding).max(peak(after));
    AtRest {
        level_dbfs: db(level),
        peak_dbfs: db(top),
        clipped: sounding
            .iter()
            .chain(after)
            .filter(|v| v.abs() >= 1.0)
            .count(),
        dc_db: if level > 0.0 {
            db(mean.abs() / level)
        } else {
            db(0.0)
        },
        tail_dbfs: db(rms(&after[after.len().saturating_sub(LAST)..])),
    }
}
