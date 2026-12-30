//! One measured value of one check, and the sound that shows it.

use serde::Serialize;

use crate::result::State;

use super::Plan;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub(crate) enum Check {
    Click,
    Zipper,
    Dropout,
    Level,
    TruePeak,
    Clipping,
    Dc,
    Tail,
    Idle,
    Stability,
    Stereo,
    Correlation,
    Thd,
    Aliasing,
    Retrigger,
    Steal,
}

impl Check {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Click => "Click",
            Self::Zipper => "Zipper",
            Self::Dropout => "Dropout",
            Self::Level => "Loudness",
            Self::TruePeak => "True peak",
            Self::Clipping => "Clipping",
            Self::Dc => "DC",
            Self::Tail => "Tail",
            Self::Idle => "Idle noise",
            Self::Stability => "Stability",
            Self::Stereo => "Stereo",
            Self::Correlation => "Correlation",
            Self::Thd => "THD+N",
            Self::Aliasing => "Inharmonic",
            Self::Retrigger => "Retrigger",
            Self::Steal => "Voice steal",
        }
    }
}

/// At most two seconds of the output, with the place to look at.
#[derive(Clone)]
pub(crate) struct Evidence {
    pub(crate) channels: Vec<Vec<f32>>,
    pub(crate) at: usize,
}

impl Evidence {
    pub(crate) fn of(channels: &[Vec<f32>], at: usize) -> Self {
        const MOST: usize = 96_000;
        let length = channels.first().map_or(0, Vec::len);
        let from = at.saturating_sub(MOST / 2).min(length.saturating_sub(MOST));
        Self {
            channels: channels
                .iter()
                .map(|c| c[from..(from + MOST).min(length)].to_vec())
                .collect(),
            at: at - from,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Reading {
    pub(crate) device: String,
    pub(crate) check: Check,
    /// The sound and the setting.
    pub(crate) on: String,
    /// The value with its unit.
    pub(crate) value: String,
    /// The number that an expectation judges, and that orders readings: larger is worse.
    pub(crate) rank: f64,
    /// Whether the check could measure this sound and setting.
    pub(crate) state: State,
    /// The part of the signal that the value is, where an expectation asks for it.
    pub(crate) share: Option<f64>,
    /// The sound to show when the reading fails.
    pub(crate) evidence: Option<Evidence>,
}

impl Reading {
    pub(super) fn new(plan: &Plan, check: Check, on: String, value: String, rank: f64) -> Self {
        Self {
            device: plan.device.into(),
            check,
            on,
            value,
            rank,
            state: State::Measured,
            share: None,
            evidence: None,
        }
    }

    pub(super) fn share(mut self, share: f64) -> Self {
        self.share = Some(share);
        self
    }

    pub(super) fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    /// With the sound around `at`.
    pub(super) fn heard_at(mut self, channels: &[Vec<f32>], at: usize) -> Self {
        self.evidence = Some(Evidence::of(channels, at));
        self
    }
}
