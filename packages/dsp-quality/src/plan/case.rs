//! The cases of a plan.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Expect, Segment, Sound};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Case {
    /// Checks that move no knob.
    Check {
        expect: Vec<Expect>,
    },
    Move(MoveCase),
    Play(PlayCase),
}

/// One parameter moves while each sound plays.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoveCase {
    pub(crate) parameter: String,
    pub(crate) play: Vec<Sound>,
    /// The fixed values of the first parameters, in declared order; empty when all keep their default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) values: Vec<f64>,
    pub(crate) course: Vec<Segment>,
    /// Seconds between the notes of a sound that dies away.
    pub(crate) retrigger: f64,
    pub(crate) expect: Vec<Expect>,
}

/// One sound with fixed values, and checks on the output.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayCase {
    pub(crate) name: String,
    pub(crate) play: Sound,
    /// The values of the first parameters, in declared order.
    pub(crate) values: Vec<f64>,
    pub(crate) seconds: f64,
    /// As the rig's cases name them (`crate::cases`), which read them.
    pub(crate) checks: Vec<Value>,
}
