//! The services of the card as the scan's need check sees them: the names of the `services/` files, and whether that listing is the whole folder. A need is
//! flagged unmet (`SCAN_NEED_UNMET`) only over a whole listing: a folder past the listing limit or a busy store may hold the file that meets it. The listing
//! is the boot's own (`CardListing`), so the menu and the provider search see the same folder.
use crate::package::loader::card_listing::{CardListing, ListingBuf, CAND_MAX};
use crate::package::loader::cards::Cards;
use crate::package::loader::discover::provided_names;
use dkheader::HardNeeds;
use dkrt_lifecycle::{Api, PackageGraph, Refusal};

pub(super) struct CardProviders {
    names: [u32; CAND_MAX],
    count: usize,
    complete: bool,
}

impl CardProviders {
    /// List `services/` of `cards` into `buf` and keep the service names. No error: a folder that cannot be listed (busy, a read error, past the limit) is not complete.
    pub(super) unsafe fn read<C: Cards>(cards: &mut C, buf: &mut ListingBuf) -> Self {
        let listing = CardListing::read(cards, b"services/\0".as_ptr(), buf);
        let mut names = [0u32; CAND_MAX];
        let count = provided_names(&buf[..listing.count()], &mut names);
        Self {
            names,
            count,
            complete: listing.complete(),
        }
    }

    /// Whether a hard need of a module is met by nothing: the planner's check over these services and the runtime's `core`, and only over a whole listing.
    pub(super) fn leaves_unmet(&self, hard: &HardNeeds, core: &[Api]) -> bool {
        self.complete && needs_unmet(hard, &self.names[..self.count], core)
    }
}

/// Whether a hard need of a module is met by nothing (`SCAN_NEED_UNMET`): the planner's own check, `PackageGraph::check_needs`, over the services `providers` (the `.dks` files
/// of the card, loaded or not, selected or not) and the capabilities `core` of the runtime and the image. Another refusal of the planner (a version) is not this flag's.
pub(super) fn needs_unmet(hard: &HardNeeds, providers: &[u32], core: &[Api]) -> bool {
    matches!(
        PackageGraph::check_needs(hard.services(), hard.platform(), providers, core),
        Err(Refusal::Unmet { .. })
    )
}
