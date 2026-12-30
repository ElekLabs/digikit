//! A part of the course of a knob.

use serde::{Deserialize, Serialize};

/// A part of the course of a knob: positions are 0 (minimum) to 1 (maximum), times are seconds.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Segment {
    Hold {
        at: f64,
        seconds: f64,
    },
    Rest {
        seconds: f64,
    },
    Sweep {
        from: f64,
        to: f64,
        seconds: f64,
        settle: f64,
    },
    Jump {
        from: f64,
        to: f64,
        settle: f64,
    },
    Wiggle {
        hz: f64,
        seconds: f64,
        settle: f64,
    },
}
