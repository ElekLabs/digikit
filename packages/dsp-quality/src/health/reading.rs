//! One measured value of one check, and the sound that shows it.

use serde::Serialize;

use crate::subject::Kind;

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
    Thd,
    Aliasing,
    Retrigger,
    Steal,
}

impl Check {
    pub(crate) const ALL: [Self; 15] = [
        Self::Click,
        Self::Zipper,
        Self::Dropout,
        Self::Level,
        Self::TruePeak,
        Self::Clipping,
        Self::Dc,
        Self::Tail,
        Self::Idle,
        Self::Stability,
        Self::Stereo,
        Self::Thd,
        Self::Aliasing,
        Self::Retrigger,
        Self::Steal,
    ];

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

#[derive(Clone, Serialize)]
pub(crate) struct Reading {
    pub(crate) module: String,
    pub(crate) device: String,
    pub(crate) check: Check,
    /// The sound and the setting.
    pub(crate) on: String,
    /// The value with its unit.
    pub(crate) value: String,
    /// Larger is worse; the overview shows the worst reading of a check.
    pub(crate) rank: f64,
    pub(crate) likely: bool,
    /// Where it holds: "device path" or "rig only".
    pub(crate) path: &'static str,
    #[serde(skip)]
    pub(crate) evidence: Option<Evidence>,
}

impl Reading {
    /// An effect runs on a device as on the rig; a machine is heard there after the stock amp envelope and filter.
    pub(super) fn new(
        plan: &Plan,
        kind: Kind,
        check: Check,
        on: String,
        value: String,
        rank: f64,
    ) -> Self {
        Self {
            module: plan.module.into(),
            device: plan.device.into(),
            check,
            on,
            value,
            rank,
            likely: false,
            path: match kind {
                Kind::Effect => "device path",
                Kind::Machine => "rig only",
            },
            evidence: None,
        }
    }

    /// Mark as a likely fault, with the sound around `at`.
    pub(super) fn likely_when(mut self, likely: bool, channels: &[Vec<f32>], at: usize) -> Self {
        if likely {
            self.likely = true;
            self.evidence = Some(Evidence::of(channels, at));
        }
        self
    }
}
