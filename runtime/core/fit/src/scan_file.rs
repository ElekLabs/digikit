//! [`set_scan_file`]: what a scan entry says of one card file: its listing and its verdict.

use crate::{set_scan_listing, Refusal};
use dkheader::{HardNeeds, Listing};
use dkrt_sdk::{DkrtScan, SCAN_COMPAT, SCAN_NEED_UNMET};

/// Fills `e` from the file's listing (none for a file whose table this reader cannot read) and its refusal. A file that does not load still lists what it is: its name,
/// kind, category and author. `unmet` judges the hard needs of a file that loads; one that does not is never hidden for a missing service.
pub fn set_scan_file(
    e: &mut DkrtScan,
    refusal: Option<Refusal>,
    listing: Option<&Listing>,
    unmet: impl FnOnce(&HardNeeds) -> bool,
) {
    if refusal.is_none() {
        e.flags |= SCAN_COMPAT;
    }
    let Some(l) = listing else {
        return;
    };
    set_scan_listing(e, l);
    if refusal.is_none() && unmet(&l.hard_needs) {
        e.flags |= SCAN_NEED_UNMET;
    }
}
