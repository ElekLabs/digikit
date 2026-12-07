//! The card a runtime is built on: how the plumbing opens it, and the writes a saved or reset session lays over a fresh one.

use std::sync::{Arc, Mutex};

use emmc_card::Card;

use super::*;

/// The first error the card image's backing hit while the guest ran.
pub(crate) type CardReadError = Arc<Mutex<Option<String>>>;

/// Opens the card image at a path as a fresh card (its saved overlay applied) with the handle of its read errors; `None` is no
/// card. The plumbing owns the files, so it hands the engine this to call.
pub(crate) type CardOpener =
    fn(Option<PathBuf>) -> Result<(Option<Card>, Option<CardReadError>), String>;

/// Whether `card` took a saved overlay (`apply_saved_overlay`) when it was built and comes from a synced card folder: a card an earlier
/// boot used. The DT2 does not run its filesystem check again on such a card (docs/findings/37-boot-load.md), so the strict readiness
/// contract (`main-panel-fs-check-v1`) can never complete and the boot gets the relaxed one, as after a soft reset. A fresh card has no
/// writes and stays strict. Only a synced folder writes `overlay.bin` at quit; a test card has overlay data too, but its firmware has
/// not run the check yet, so it stays strict (tests that want the relaxed check ask for it).
pub(crate) fn saved_overlay_applied(card: Option<&Card>, synced: bool) -> bool {
    synced && card.is_some_and(|c| c.overlay_len() > 0)
}

/// Lay sectors the guest wrote over a fresh card.
pub(crate) fn apply_overlay_sectors(
    card: &mut Card,
    sectors: &[emmc_card::CardOverlaySector],
) -> Result<(), String> {
    let state = emmc_card::CardCheckpoint {
        blocks: card.blocks(),
        rca: card.rca(),
        selected: card.selected(),
        overlay: Default::default(),
    };
    card.restore_checkpoint_sectors(&state, sectors)
        .map_err(|e| format!("{e:?}"))
}

impl Engine {
    /// Build a runtime of the firmware `bytes` on the card image `image`; `synced` says the card comes from a synced card folder.
    pub(in crate::engine) fn build_runtime(
        &self,
        bytes: &[u8],
        image: Option<PathBuf>,
        synced: bool,
    ) -> Result<(Runtime, Option<CardReadError>), String> {
        let (card, error) = (self.open_card)(image)?;
        let used_card = saved_overlay_applied(card.as_ref(), synced);
        let runtime = self.load_options().runtime(bytes, card, used_card)?;
        Ok((runtime, error))
    }
}
