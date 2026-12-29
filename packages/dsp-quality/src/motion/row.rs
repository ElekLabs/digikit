//! One knob, one sound, one motion, and what was measured.

use serde::Serialize;

use super::course::Motion;
use crate::measure::{FLOOR_DB, MotionFaults};

/// A change under this level against the still render says that the knob does nothing to this sound.
pub(super) const NO_EFFECT_DB: f64 = -80.0;
/// Added faults from these levels on are listed as likely. They choose what the page shows; they are no limits.
const CLICK_DB: f64 = -50.0;
const ZIPPER_DB: f64 = -60.0;
const DIP_DB: f64 = -20.0;
/// Rests with a residual above these levels are noise or sharp edges that hide the fault; such a row is not listed.
const HIDES_CLICK_DB: f64 = -20.0;
const HIDES_ZIPPER_DB: f64 = -30.0;

#[derive(Clone, Serialize)]
pub(crate) struct Row {
    pub(crate) module: String,
    pub(crate) device: String,
    pub(crate) knob: String,
    #[serde(skip)]
    pub(crate) knob_index: usize,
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
    /// The exact comparison: how much the motion changes the sound.
    pub(crate) change_db: f64,
    pub(crate) channel: usize,
}

impl Row {
    /// Why the measures say nothing, when they do not.
    pub(crate) fn unjudged(&self) -> Option<&'static str> {
        if self.faults.is_none() {
            Some("silent at rest")
        } else if self.change_db < NO_EFFECT_DB {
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

    pub(crate) fn click(&self) -> bool {
        !self.pitch
            && self.measured().is_some_and(|f| {
                f.click.added()
                    && f.click.moving_db >= CLICK_DB
                    && f.click.rest_db <= HIDES_CLICK_DB
            })
    }

    pub(crate) fn zipper(&self) -> bool {
        !self.pitch
            && self.measured().is_some_and(|f| {
                f.zipper.added()
                    && f.zipper.moving_db >= ZIPPER_DB
                    && f.zipper.rest_db <= HIDES_ZIPPER_DB
            })
    }

    pub(crate) fn dropout(&self) -> bool {
        !self.struck && self.measured().is_some_and(|f| f.dip_db <= DIP_DB)
    }

    pub(crate) fn likely(&self) -> bool {
        self.click() || self.zipper() || self.dropout()
    }

    /// The level that results are sorted by: that of a click or zipper noise the movement adds; a dropout counts as -20 dB.
    pub(crate) fn severity(&self) -> f64 {
        let Some(f) = self.measured() else {
            return FLOOR_DB;
        };
        let dropout = if self.dropout() { DIP_DB } else { FLOOR_DB };
        [f.click, f.zipper]
            .into_iter()
            .filter(crate::measure::Fault::added)
            .map(|fault| fault.moving_db)
            .fold(dropout, f64::max)
    }
}
