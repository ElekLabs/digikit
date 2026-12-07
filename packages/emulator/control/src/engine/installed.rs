//! What a load installed, for the plumbing to settle once the engine call has returned.

use super::*;

/// How a load made the runtime it installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstalledAs {
    /// A stock image's ready state.
    Stock,
    /// The base image's ready state, with the DSP difference applied after.
    StockOver,
    /// A patched image's ready pair (a hit or a finished coupled cold boot).
    PatchedPair,
    /// A patched image on ColdFire only.
    PatchedCold,
}

/// The runtime a load installed: the card it mounts and the handle of that card's read errors.
pub(crate) struct Installed {
    pub(crate) how: InstalledAs,
    pub(crate) card: Option<PathBuf>,
    pub(crate) card_error: Option<CardReadError>,
}

impl Engine {
    pub(super) fn note_install(
        &mut self,
        how: InstalledAs,
        card: Option<PathBuf>,
        card_error: Option<CardReadError>,
    ) {
        self.installed = Some(Installed {
            how,
            card,
            card_error,
        });
    }

    /// The install a load made since the last call: the plumbing settles its own state for it (the card's +Drive folder, the mirror,
    /// the card's read errors) whether the load went on to succeed or not.
    pub(crate) fn take_installed(&mut self) -> Option<Installed> {
        self.installed.take()
    }
}
