//! How a knob moves over one take, and which stretches of the take rest or move. Every take holds its own rests at the
//! positions the motions pass, so that one recording is enough to judge it.

use std::{f64::consts::TAU, ops::Range};

use serde::Serialize;

pub(crate) use crate::measure::BLOCK;
/// 0.25 s: the unit of a course and the retrigger interval of a sound that dies away.
const UNIT: usize = 375;
/// Where in a unit a jump falls, clear of the onset at its start.
const JUMP_AT: usize = 93;
/// 0.25 s after a motion: the device smoother (22 ms) is within one step of its end there.
const AFTER_JUMP: usize = UNIT;
const SETTLE: usize = UNIT;
const WIGGLE_HZ: f64 = 8.0;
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
    /// Rest at the minimum, sweep up over 2 s, jump down and up again, wiggle over the whole range around the middle. A quick run ends before the wiggle.
    pub(crate) fn continuous(wiggle: bool) -> Self {
        let mut c = Self::default();
        c.hold(UNIT, 0.0);
        c.rest(2 * UNIT, 0.0);
        let start = c.len();
        for i in 0..8 * UNIT {
            c.positions.push(i as f64 / (8 * UNIT - 1) as f64);
        }
        c.hold(SETTLE, 1.0);
        c.motion(Motion::Sweep, start);
        c.rest_to(14 * UNIT, 1.0);
        c.jump(14 * UNIT, 1.0, 0.0);
        c.rest_to(17 * UNIT, 0.0);
        c.jump(17 * UNIT, 0.0, 1.0);
        c.rest_to(20 * UNIT, 1.0);
        c.hold(JUMP_AT, 1.0);
        c.hold(SETTLE, 0.5);
        c.rest_to(23 * UNIT, 0.5);
        if !wiggle {
            return c;
        }
        let start = c.len();
        for i in 0..4 * UNIT {
            let t = (i * BLOCK) as f64 / 48_000.0;
            c.positions.push(0.5 + 0.5 * (TAU * WIGGLE_HZ * t).sin());
        }
        c.hold(SETTLE, 0.5);
        c.motion(Motion::Wiggle, start);
        c.rest_to(30 * UNIT, 0.5);
        c
    }

    /// For a knob of choices: rest, jump to the other end, rest, jump back.
    pub(crate) fn stepped() -> Self {
        let mut c = Self::default();
        c.hold(UNIT, 0.0);
        c.rest(2 * UNIT, 0.0);
        c.jump(3 * UNIT, 0.0, 1.0);
        c.rest_to(6 * UNIT, 1.0);
        c.jump(6 * UNIT, 1.0, 0.0);
        c.rest_to(9 * UNIT, 0.0);
        c
    }

    pub(crate) fn blocks(&self) -> usize {
        self.positions.len()
    }

    /// The blocks of the triggers of a sound that is struck again every unit (`again`), or once.
    pub(crate) fn triggers(blocks: usize, again: bool) -> Vec<usize> {
        (0..blocks)
            .step_by(UNIT)
            .take(if again { usize::MAX } else { 1 })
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

    fn rest_to(&mut self, block: usize, position: f64) {
        self.rest(block - self.len(), position);
    }

    fn motion(&mut self, motion: Motion, start: usize) {
        self.motions
            .push((motion, start * BLOCK..self.len() * BLOCK));
    }

    fn jump(&mut self, unit_start: usize, from: f64, to: f64) {
        self.hold(unit_start + JUMP_AT - self.len(), from);
        let start = self.len() - ONSET_BEFORE;
        self.hold(AFTER_JUMP, to);
        self.motion(Motion::Jump, start);
    }
}
