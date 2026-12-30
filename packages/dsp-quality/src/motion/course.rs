//! How a knob moves over one take, and which stretches of the take rest or move, made from the segments of a plan. Every take
//! holds its own rests at the positions the motions pass, so that one recording is enough to judge it.

use std::{f64::consts::TAU, ops::Range};

use serde::Serialize;

pub(crate) use crate::measure::BLOCK;
use crate::plan::Segment;
const BLOCKS_PER_SECOND: f64 = 48_000.0 / BLOCK as f64;
/// Around an onset that the take holds on purpose, in blocks: 1 ms before to 50 ms after, past the noise burst of a plucked or
/// struck sound.
const ONSET_BEFORE: usize = 2;
const ONSET_AFTER: usize = 75;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub(crate) enum Motion {
    Sweep,
    Jump,
    Wiggle,
}

impl Motion {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Sweep => "slow sweep",
            Self::Jump => "jump",
            Self::Wiggle => "fast wiggle",
        }
    }
}

/// Stretches are in samples, positions are one for each block.
#[derive(Debug, Default, Serialize)]
pub(crate) struct Course {
    pub(crate) positions: Vec<f64>,
    pub(crate) rest: Vec<Range<usize>>,
    pub(crate) motions: Vec<(Motion, Range<usize>)>,
}

impl Course {
    /// The course that `segments` of a plan state. A position is one for each block.
    pub(crate) fn of(segments: &[Segment]) -> Result<Self, String> {
        let mut c = Self::default();
        for &segment in segments {
            match segment {
                Segment::Hold { at, seconds } => c.hold(blocks_of(seconds), at),
                Segment::Rest { seconds } => {
                    let at = c
                        .positions
                        .last()
                        .copied()
                        .ok_or("a course cannot start with a rest")?;
                    c.rest(blocks_of(seconds), at);
                }
                Segment::Sweep {
                    from,
                    to,
                    seconds,
                    settle,
                } => {
                    let (start, n) = (c.len(), blocks_of(seconds));
                    for i in 0..n {
                        let part = i as f64 / (n.max(2) - 1) as f64;
                        c.positions.push(from + (to - from) * part);
                    }
                    c.hold(blocks_of(settle), to);
                    c.motion(Motion::Sweep, start);
                }
                // the measured stretch starts just before the step
                Segment::Jump { to, settle, .. } => {
                    let start = c
                        .len()
                        .checked_sub(ONSET_BEFORE)
                        .ok_or("a course cannot start with a jump")?;
                    c.hold(blocks_of(settle), to);
                    c.motion(Motion::Jump, start);
                }
                Segment::Wiggle {
                    hz,
                    seconds,
                    settle,
                } => {
                    let start = c.len();
                    for i in 0..blocks_of(seconds) {
                        let t = (i * BLOCK) as f64 / 48_000.0;
                        c.positions.push(0.5 + 0.5 * (TAU * hz * t).sin());
                    }
                    c.hold(blocks_of(settle), 0.5);
                    c.motion(Motion::Wiggle, start);
                }
            }
        }
        if c.motions.is_empty() {
            return Err("a course needs a movement".into());
        }
        Ok(c)
    }

    pub(crate) fn blocks(&self) -> usize {
        self.positions.len()
    }

    /// The blocks of the triggers of a sound that is struck again every `interval` seconds, or once.
    pub(crate) fn triggers(blocks: usize, again: Option<f64>) -> Vec<usize> {
        (0..blocks)
            .step_by(again.map_or(1, blocks_of).max(1))
            .take(if again.is_some() { usize::MAX } else { 1 })
            .collect()
    }

    /// The sample stretches around onsets at `triggers`.
    pub(crate) fn onsets(triggers: &[usize]) -> Vec<Range<usize>> {
        triggers
            .iter()
            .map(|&k| k.saturating_sub(ONSET_BEFORE) * BLOCK..(k + ONSET_AFTER) * BLOCK)
            .collect()
    }

    fn len(&self) -> usize {
        self.positions.len()
    }

    fn hold(&mut self, blocks: usize, position: f64) {
        self.positions.extend(std::iter::repeat_n(position, blocks));
    }

    fn rest(&mut self, blocks: usize, position: f64) {
        let start = self.len();
        self.hold(blocks, position);
        self.rest.push(start * BLOCK..self.len() * BLOCK);
    }

    fn motion(&mut self, motion: Motion, start: usize) {
        self.motions
            .push((motion, start * BLOCK..self.len() * BLOCK));
    }
}

fn blocks_of(seconds: f64) -> usize {
    (seconds * BLOCKS_PER_SECOND).round() as usize
}
