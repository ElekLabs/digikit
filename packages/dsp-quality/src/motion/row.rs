//! One knob, one sound, one motion, and what was measured.

use serde::Serialize;

use super::course::Motion;
use crate::measure::{FLOOR_DB, Fault, MotionFaults};

/// A change under this level against the still render says that the knob does nothing to this sound.
pub(super) const NO_EFFECT_DB: f64 = -80.0;
/// Added faults from these levels on are listed as likely. They choose what the page shows; they are no limits.
const CLICK_DB: f64 = -50.0;
const ZIPPER_DB: f64 = -60.0;
const DIP_DB: f64 = -20.0;
/// Rests with a residual above these levels are noise or sharp edges that hide the fault; such a row is not listed.
const HIDES_CLICK_DB: f64 = -20.0;
const HIDES_ZIPPER_DB: f64 = -30.0;

/// What one measure says about a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Verdict {
    /// It could not say: not measured, hidden by the sound, or not counted for this knob.
    Unjudged,
    Clean,
    /// The level of the fault in dB.
    Fault(f64),
}

/// The measures of a knob movement, in the order in which a row shows them.
#[derive(Clone, Copy)]
enum Measure {
    Dropout,
    Click,
    Zipper,
}

impl Measure {
    const ALL: [Self; 3] = [Self::Dropout, Self::Click, Self::Zipper];

    /// What the measure says of one channel, whatever the knob is.
    fn of(self, faults: MotionFaults) -> Verdict {
        let noise = |fault: Fault, hides: f64, from: f64| {
            if fault.rest_db > hides {
                Verdict::Unjudged
            } else if fault.added() && fault.moving_db >= from {
                Verdict::Fault(fault.moving_db)
            } else {
                Verdict::Clean
            }
        };
        match self {
            Self::Click => noise(faults.click, HIDES_CLICK_DB, CLICK_DB),
            Self::Zipper => noise(faults.zipper, HIDES_ZIPPER_DB, ZIPPER_DB),
            Self::Dropout => match faults.dip_db {
                None => Verdict::Unjudged,
                Some(db) if db <= DIP_DB => Verdict::Fault(db),
                Some(_) => Verdict::Clean,
            },
        }
    }

    /// How bad a channel is by this measure: a fault before a clean result before none, then the worse number.
    fn rank(self, faults: MotionFaults) -> (u8, f64) {
        let number = match self {
            Self::Click => faults.click.moving_db,
            Self::Zipper => faults.zipper.moving_db,
            Self::Dropout => -faults.dip_db.unwrap_or(0.0),
        };
        let class = match self.of(faults) {
            Verdict::Fault(_) => 2,
            Verdict::Clean => 1,
            Verdict::Unjudged => 0,
        };
        (class, number)
    }

    /// The channel that is worst by this measure, the first of equal ones.
    fn worst(self, channels: &[Option<MotionFaults>]) -> Option<(usize, MotionFaults)> {
        channels
            .iter()
            .enumerate()
            .filter_map(|(i, faults)| faults.map(|f| (i, f)))
            .reduce(|held, next| {
                if self.rank(next.1) > self.rank(held.1) {
                    next
                } else {
                    held
                }
            })
    }
}

/// The faults of the channels as one: each measure from the channel that is worst by it. With them the channel to show: the one
/// with the fault of the first measure that has one.
pub(super) fn of_channels(channels: &[Option<MotionFaults>]) -> (Option<MotionFaults>, usize) {
    let [dropout, click, zipper] = Measure::ALL.map(|m| m.worst(channels));
    let (Some(dropout), Some(click), Some(zipper)) = (dropout, click, zipper) else {
        return (None, 0);
    };
    let merged = MotionFaults {
        click: click.1.click,
        zipper: zipper.1.zipper,
        dip_db: dropout.1.dip_db,
    };
    let shown = Measure::ALL
        .into_iter()
        .zip([dropout, click, zipper])
        .find(|(measure, (_, f))| matches!(measure.of(*f), Verdict::Fault(_)))
        .map_or(click.0, |(_, (channel, _))| channel);
    (Some(merged), shown)
}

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

    fn verdict(&self, measure: Measure) -> Verdict {
        // a pitch knob asks for what click and zipper see, and a struck sound ends on its own
        let counted = match measure {
            Measure::Click | Measure::Zipper => !self.pitch,
            Measure::Dropout => !self.struck,
        };
        match self.measured() {
            Some(faults) if counted => measure.of(faults),
            _ => Verdict::Unjudged,
        }
    }

    pub(crate) fn click_verdict(&self) -> Verdict {
        self.verdict(Measure::Click)
    }

    pub(crate) fn zipper_verdict(&self) -> Verdict {
        self.verdict(Measure::Zipper)
    }

    pub(crate) fn dropout_verdict(&self) -> Verdict {
        self.verdict(Measure::Dropout)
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
        matches!(self.click_verdict(), Verdict::Fault(_))
    }

    pub(crate) fn zipper(&self) -> bool {
        matches!(self.zipper_verdict(), Verdict::Fault(_))
    }

    pub(crate) fn dropout(&self) -> bool {
        matches!(self.dropout_verdict(), Verdict::Fault(_))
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
