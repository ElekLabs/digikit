//! What a play with fixed values feeds an effect.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Input {
    Sine {
        hz: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dbfs: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amp: Option<f64>,
    },
    /// Float32 words in a file beside the test file, 64 for each block.
    Recording {
        file: String,
    },
    SquareNoise {
        amp: f64,
    },
    /// The first note of a machine.
    Note {
        note: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        velocity: Option<u32>,
    },
    Unrepeating,
}
