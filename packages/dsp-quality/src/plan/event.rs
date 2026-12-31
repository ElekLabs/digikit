//! What happens to a machine's voice at the start of a step.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Event {
    Note {
        note: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        velocity: Option<u32>,
    },
    /// The same note again.
    Strike,
    Release,
    /// The firmware stops the voice with no release.
    VoiceOff,
    /// The sample of a pool slot is replaced under the voice.
    Replaced {
        slot: u32,
    },
}
