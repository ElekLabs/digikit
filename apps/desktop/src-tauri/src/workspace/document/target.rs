use serde::{Deserialize, Serialize};

/// Which target of a workspace is active: its emulator, or a device on a MIDI port. A workspace keeps both sections; this names the one
/// in use.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TargetKind {
    #[default]
    Emulator,
    Hardware,
}
