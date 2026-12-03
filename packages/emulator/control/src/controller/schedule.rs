//! Inputs scheduled at an emulated frame.

use super::*;

/// Guest instructions NO is held when the controller closes the boot modal.
pub(super) const NO_HOLD: u64 = 2_000_000;

pub(super) struct Scheduled {
    pub(super) at: u64,
    pub(super) action: Action,
}
