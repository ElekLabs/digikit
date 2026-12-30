//! What a knob movement adds to one recording: each 20 ms window of a moving stretch against the rest at the knob positions
//! that the window passes.

use std::ops::Range;

use serde::Serialize;

use super::level::{db, peak, rms};

/// Samples per knob position: the DSP block.
pub const BLOCK: usize = 32;
/// 20 ms: longer than the step interval of a knob turned over its range in two seconds.
const WINDOW: usize = 960;
/// 0.1 s before a window: a knob that moved there still settles in the window.
const BEFORE: usize = 150;
/// A rise over the rest under this is not counted as added. It orders results; it is no limit.
const ADDED_DB: f64 = 6.0;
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

    pub fn added(&self) -> bool {
        self.excess_db() >= ADDED_DB
    }

    /// An added fault before one that is not, then the louder one.
    fn worse(self, other: Self) -> Self {
        if (other.added(), other.moving_db) > (self.added(), self.moving_db) {
            other
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct MotionFaults {
    /// The largest single value of the residual.
    pub click: Fault,
    /// Noise that stays: the level that several windows of a stretch reach.
    pub zipper: Fault,
    /// The quietest window of the movement against the quietest window of the rests beside it, 0 or less; `None` when no
    /// window could be compared, as beside a silent rest.
    pub dip_db: Option<f64>,
}

impl MotionFaults {
    /// The worst of each measure, for channels of one take.
    pub fn worst(self, other: Self) -> Self {
        Self {
            click: self.click.worse(other.click),
            zipper: self.zipper.worse(other.zipper),
            dip_db: deepest(self.dip_db, other.dip_db),
        }
    }
}

fn deepest(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    [a, b].into_iter().flatten().reduce(f64::min)
}

/// Which parts of a recording rest and which move. `positions` holds the knob position (0 to 1) of each [`BLOCK`] samples.
pub struct Moving<'a> {
    pub positions: &'a [f64],
    pub rests: &'a [Range<usize>],
    pub motion: &'a [Range<usize>],
}

impl Moving<'_> {
    /// The knob positions from `BEFORE` blocks before `window` to its end.
    fn span(&self, window: &Range<usize>) -> (f64, f64) {
        let last = ((window.end - 1) / BLOCK).min(self.positions.len() - 1);
        let first = (window.start / BLOCK).saturating_sub(BEFORE).min(last);
        self.positions[first..=last]
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)))
    }

    /// The rest stretches at the neighbouring knob positions: the closest ones at or under the lower end of `span`, and at or
    /// over its upper end.
    fn rests_beside(&self, (lo, hi): (f64, f64)) -> impl Iterator<Item = usize> {
        let at = |r: &Range<usize>| self.positions[(r.start / BLOCK).min(self.positions.len() - 1)];
        let held: Vec<f64> = self.rests.iter().map(at).collect();
        let under = held
            .iter()
            .copied()
            .filter(|&p| p <= lo + 1e-9)
            .reduce(f64::max);
        let over = held
            .iter()
            .copied()
            .filter(|&p| p >= hi - 1e-9)
            .reduce(f64::min);
        // a span past the outermost rests has one neighbour
        (0..held.len()).filter(move |&i| {
            [under, over]
                .into_iter()
                .flatten()
                .any(|p| (held[i] - p).abs() < 1e-9)
        })
    }
}

fn windows(range: &Range<usize>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = range
        .clone()
        .step_by(WINDOW)
        .map(|start| start..(start + WINDOW).min(range.end))
        .collect();
    // a short last window says less than a whole one
    if out.len() > 1 && out.last().is_some_and(|w| w.len() < WINDOW) {
        out.pop();
    }
    out
}

/// How many windows must reach a level for it to be noise and not single clicks.
fn several(windows: usize) -> usize {
    windows.div_ceil(10).max(3).min(windows)
}

struct Rest {
    click: f64,
    noise: f64,
    quietest: f64,
}

fn rest_of(signal: &[f32], residual: &[f32], range: &Range<usize>) -> Rest {
    let windows = windows(range);
    let mut noise: Vec<f64> = windows.iter().map(|w| rms(&residual[w.clone()])).collect();
    noise.sort_by(|a, b| b.total_cmp(a));
    Rest {
        click: peak(&residual[range.clone()]),
        noise: noise[several(noise.len()) - 1],
        quietest: windows
            .iter()
            .map(|w| rms(&signal[w.clone()]))
            .fold(f64::MAX, f64::min),
    }
}

/// `residual` is that of the signal ([`super::residual`]); `None` when the rests are silent or a list is empty.
pub fn motion_faults(signal: &[f32], residual: &[f32], take: &Moving) -> Option<MotionFaults> {
    let loudest = take
        .rests
        .iter()
        .map(|range| rms(&signal[range.clone()]))
        .fold(0.0, f64::max);
    if loudest < SILENCE || take.positions.is_empty() {
        return None;
    }
    let level = |x: f64| db(x / loudest);
    let rests: Vec<Rest> = take
        .rests
        .iter()
        .map(|r| rest_of(signal, residual, r))
        .collect();
    let mut out: Option<MotionFaults> = None;
    for stretch in take.motion.iter().filter(|r| !r.is_empty()) {
        let (mut clicks, mut noise, mut dip_db) = (Vec::new(), Vec::new(), None);
        for window in windows(stretch) {
            let beside: Vec<usize> = take.rests_beside(take.span(&window)).collect();
            let top = |measure: fn(&Rest) -> f64| {
                beside
                    .iter()
                    .map(|&i| measure(&rests[i]))
                    .fold(0.0, f64::max)
            };
            clicks.push(Fault {
                moving_db: level(peak(&residual[window.clone()])),
                rest_db: level(top(|r| r.click)),
            });
            noise.push(Fault {
                moving_db: level(rms(&residual[window.clone()])),
                rest_db: level(top(|r| r.noise)),
            });
            let quietest = beside
                .iter()
                .map(|&i| rests[i].quietest)
                .fold(f64::MAX, f64::min);
            if quietest >= SILENCE && window.len() == WINDOW {
                let found = db(rms(&signal[window]) / quietest).min(0.0);
                dip_db = deepest(dip_db, Some(found));
            }
        }
        let click = clicks.into_iter().reduce(Fault::worse)?;
        noise.sort_by(|a, b| {
            (b.added(), b.moving_db)
                .partial_cmp(&(a.added(), a.moving_db))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let k = several(noise.len());
        let zipper = if noise.iter().filter(|w| w.added()).count() >= k {
            noise[k - 1]
        } else {
            noise.sort_by(|a, b| a.moving_db.total_cmp(&b.moving_db));
            let middle = noise[noise.len() / 2];
            Fault {
                rest_db: middle.rest_db.max(middle.moving_db - ADDED_DB + 0.1),
                ..middle
            }
        };
        let found = MotionFaults {
            click,
            zipper,
            dip_db,
        };
        out = Some(out.map_or(found, |held| held.worst(found)));
    }
    out
}
