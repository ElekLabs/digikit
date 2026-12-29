//! Zipper noise and clicks of one recording: what is left while the knob moves against what is left while it rests.

use std::ops::Range;

use serde::Serialize;

use super::{
    click::loudest_click,
    level::{db, rms},
    zipper::roughest_median,
};

/// A recording with no rest stretch above this RMS (-90 dBFS) holds nothing that a fault could be judged against.
const SILENCE: f64 = 3.2e-5;

/// Levels in dB against the loudest resting signal.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Fault {
    pub moving_db: f64,
    pub rest_db: f64,
}

impl Fault {
    /// What the movement adds.
    pub fn excess_db(&self) -> f64 {
        self.moving_db - self.rest_db
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct MotionFaults {
    pub click: Fault,
    pub zipper: Fault,
}

/// `rest` and `motion` are sample ranges of the signal; the rests show the knob at the positions the motion passes.
/// `residual` is that of the signal ([`super::residual`]); `None` when the rests are silent or a list is empty.
pub fn motion_faults(
    signal: &[f32],
    residual: &[f32],
    rest: &[Range<usize>],
    motion: &[Range<usize>],
) -> Option<MotionFaults> {
    let reference = rest
        .iter()
        .map(|range| rms(&signal[range.clone()]))
        .fold(0.0, f64::max);
    if reference < SILENCE || motion.is_empty() {
        return None;
    }
    let fault = |measure: fn(&[f32], &[Range<usize>]) -> f64| Fault {
        moving_db: db(measure(residual, motion) / reference),
        rest_db: db(measure(residual, rest) / reference),
    };
    Some(MotionFaults {
        click: fault(loudest_click),
        zipper: fault(roughest_median),
    })
}
