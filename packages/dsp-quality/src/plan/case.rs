//! The cases of a plan.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Expect, Input, Load, Segment, Sound, Step};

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

/// One input with values that are fixed for each step, and checks on the output.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayCase {
    pub(crate) name: String,
    pub(crate) play: Input,
    pub(crate) steps: Vec<Step>,
    /// As the rig's cases name them (`crate::cases`), which read them.
    pub(crate) checks: Vec<Value>,
    /// The pool as a machine's voice finds it at the first block.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) samples: Vec<Load>,
    /// The track whose playhead the machine publishes.
    #[serde(
        default,
        rename = "playheadOn",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) playhead_on: Option<u32>,
    /// The track of the voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) track: Option<u32>,
    /// Why the device cannot run the case.
    #[serde(default, rename = "notRun", skip_serializing_if = "Option::is_none")]
    pub(crate) not_run: Option<String>,
}
