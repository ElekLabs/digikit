//! The memory an anchor of a port lives in.

use serde::{Deserialize, Serialize};

/// The memory an anchor's bytes live in. The peer CPU's program (section `cf2` of a two-CPU device) shares MAIN's address range, so an address alone does not say
/// which image holds the bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    /// The image the anchor's cpu names: MAIN's ColdFire image, or the DSP stream for a SHARC anchor (every anchor of a port that does not say otherwise).
    #[default]
    Main,
    /// The peer ColdFire program section, loaded at `[container] cf2_base` of the device file. Read-only: no patch op, hook or write may name such an anchor.
    Peer,
}

impl Space {
    pub(crate) fn is_main(&self) -> bool {
        *self == Space::Main
    }
}
