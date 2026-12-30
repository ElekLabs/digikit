//! One recording of a knob movement, with what is needed to judge it. A render of the rig makes one; a capture of another runner
//! (emulator, device) with the same fields is judged the same way.

use std::ops::Range;

use super::course::Motion;
use crate::measure::{MotionFaults, Moving, motion_faults, residual, without};

pub(crate) struct Recording {
    /// The output at 48 kHz, one for each channel.
    pub(crate) channels: Vec<Vec<f32>>,
    /// The knob position (0 to 1) as set, for each 32 samples.
    pub(crate) positions: Vec<f64>,
    /// Stretches in which the knob rests.
    pub(crate) rests: Vec<Range<usize>>,
    pub(crate) motions: Vec<(Motion, Range<usize>)>,
    /// Stretches around note onsets; they are not judged.
    pub(crate) onsets: Vec<Range<usize>>,
}

impl Recording {
    pub(crate) fn motion(&self, kind: Motion) -> Vec<Range<usize>> {
        let ranges: Vec<Range<usize>> = self
            .motions
            .iter()
            .filter(|(k, _)| *k == kind)
            .map(|(_, range)| range.clone())
            .collect();
        without(&ranges, &self.onsets)
    }

    /// The faults of one kind of motion in each channel.
    pub(crate) fn faults(&self, kind: Motion, residuals: &[Vec<f32>]) -> Vec<Option<MotionFaults>> {
        let rests = without(&self.rests, &self.onsets);
        let motion = self.motion(kind);
        let take = Moving {
            positions: &self.positions,
            rests: &rests,
            motion: &motion,
        };
        self.channels
            .iter()
            .zip(residuals)
            .map(|(signal, left)| motion_faults(signal, left, &take))
            .collect()
    }

    pub(crate) fn residuals(&self) -> Vec<Vec<f32>> {
        self.channels.iter().map(|x| residual(x)).collect()
    }
}
