//! `ClaimConflict`: why a claim on a track was refused: the lowest track of the claim that another module owns, and that module.
//!
//! `TrackOwners::claim` returns it; the service turns it into `E_CLAIMED` and the log record (`ShapeLog`), so both name the same track and owner.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimConflict {
    track: u32,
    owner: u8,
}

impl ClaimConflict {
    pub(crate) const fn new(track: u32, owner: u8) -> ClaimConflict {
        ClaimConflict { track, owner }
    }

    /// The track the claim could not take.
    pub fn track(&self) -> u32 {
        self.track
    }

    /// The module that owns it (a record + 1; 0 when the claim named no module).
    pub fn owner(&self) -> u8 {
        self.owner
    }
}
