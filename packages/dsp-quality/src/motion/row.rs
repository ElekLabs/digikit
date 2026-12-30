//! One knob, one sound, one motion, and what was measured.

use serde::Serialize;

use super::course::Motion;
use crate::measure::{Fault, MotionFaults};

/// A change under this level against the still render says that the knob does nothing to this sound.
pub(super) const NO_EFFECT_DB: f64 = -80.0;
/// Rests with a residual above these levels are noise or sharp edges that hide the fault.
const HIDES_CLICK_DB: f64 = -20.0;
const HIDES_ZIPPER_DB: f64 = -30.0;

/// How bad the channels are by one measure: the one that could be judged and adds something, then the worse number.
fn worst(
    channels: &[Option<MotionFaults>],
    rank: impl Fn(&MotionFaults) -> (u8, f64),
) -> Option<(usize, MotionFaults)> {
    channels
        .iter()
        .enumerate()
        .filter_map(|(i, faults)| faults.map(|f| (i, f)))
        .reduce(|held, next| {
            if rank(&next.1) > rank(&held.1) {
                next
            } else {
                held
            }
        })
}

fn noise(fault: Fault, hides: f64) -> (u8, f64) {
    let class = match () {
        () if fault.rest_db > hides => 0,
        () if fault.added() => 2,
        () => 1,
    };
    (class, fault.moving_db)
}

/// The faults of the channels as one: each measure from the channel that is worst by it. With them the channel to show: the
/// one that a click is added to, else the one with added zipper noise.
pub(super) fn of_channels(channels: &[Option<MotionFaults>]) -> (Option<MotionFaults>, usize) {
    let dropout = worst(channels, |f| {
        let db = f.dip_db.unwrap_or(0.0);
        (u8::from(f.dip_db.is_some()), -db)
    });
    let click = worst(channels, |f| noise(f.click, HIDES_CLICK_DB));
    let zipper = worst(channels, |f| noise(f.zipper, HIDES_ZIPPER_DB));
    let (Some(dropout), Some(click), Some(zipper)) = (dropout, click, zipper) else {
        return (None, 0);
    };
    let merged = MotionFaults {
        click: click.1.click,
        zipper: zipper.1.zipper,
        dip_db: dropout.1.dip_db,
    };
    let added = |fault: Fault, hides| noise(fault, hides).0 == 2;
    let shown = match () {
        () if added(click.1.click, HIDES_CLICK_DB) => click.0,
        () if added(zipper.1.zipper, HIDES_ZIPPER_DB) => zipper.0,
        () => dropout.0,
    };
    (Some(merged), shown)
}

#[derive(Clone, Serialize)]
pub(crate) struct Row {
    pub(crate) module: String,
    pub(crate) device: String,
    pub(crate) knob: String,
    #[serde(skip)]
    pub(crate) knob_index: usize,
    /// The case of the plan that the take is of: two cases can move one knob.
    #[serde(skip)]
    pub(crate) case_index: usize,
    pub(crate) stepped: bool,
    /// The knob changes the pitch, which the measures count like a fault.
    pub(crate) pitch: bool,
    pub(crate) stimulus: String,
    #[serde(skip)]
    pub(crate) stimulus_index: usize,
    /// The note was struck again every 0.25 s.
    pub(crate) struck: bool,
    pub(crate) motion: &'static str,
    #[serde(skip)]
    pub(crate) kind: Motion,
    pub(crate) faults: Option<MotionFaults>,
    /// The exact comparison: how much the motion changes the sound; `None` without a still take.
    pub(crate) change_db: Option<f64>,
    /// Why the take proves nothing about this row, whatever its measures say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) refused: Option<&'static str>,
    pub(crate) channel: usize,
}

impl Row {
    /// Why the measures say nothing, when they do not.
    pub(crate) fn unjudged(&self) -> Option<&'static str> {
        if self.refused.is_some() {
            self.refused
        } else if self.faults.is_none() {
            Some("silent at rest")
        } else if self.change_db.is_some_and(|db| db < NO_EFFECT_DB) {
            Some("no effect on this sound")
        } else {
            None
        }
    }

    pub(crate) fn measured(&self) -> Option<MotionFaults> {
        self.faults.filter(|_| self.unjudged().is_none())
    }

    /// The rests are so rough that an added click, or added zipper noise, would hide in them.
    pub(crate) fn blind(&self) -> (bool, bool) {
        self.faults.map_or((true, true), |f| {
            (
                f.click.rest_db > HIDES_CLICK_DB,
                f.zipper.rest_db > HIDES_ZIPPER_DB,
            )
        })
    }
}
