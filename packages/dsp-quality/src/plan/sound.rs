//! What plays during a case.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Sound {
    Sine {
        hz: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dbfs: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amp: Option<f64>,
    },
    Chord,
    Note {
        note: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        velocity: Option<u32>,
    },
    SineSample {
        hz: f64,
    },
}
