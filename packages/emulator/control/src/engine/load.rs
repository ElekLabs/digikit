//! Getting from the running firmware to new bytes: the plan, the stock and hot loads, the patched loads and the ready pair they
//! install.
//!
//! The plumbing parses the request, reads the files, chooses the snapshot store's entries and takes its boot lock. The engine
//! decides how the guest gets from what runs to the new image (restore a stock ready state, write the changed DSP words, boot a
//! patched MAIN on ColdFire, or install a coupled ready pair), builds and installs the runtime and reports what it did.

use super::*;

mod hot;
mod patched_cold;
mod plan;
mod stock;

pub(crate) use patched_cold::ColdFireLoad;
pub(crate) use plan::LoadPlan;

/// Where a load starts the guest from: whatever is cached (`Auto`), only the cache (`Snapshot`) or a boot (`Cold`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    Auto,
    Snapshot,
    Cold,
}

impl Start {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text {
            "auto" => Some(Self::Auto),
            "snapshot" => Some(Self::Snapshot),
            "cold" => Some(Self::Cold),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Snapshot => "snapshot",
            Self::Cold => "cold",
        }
    }
}
