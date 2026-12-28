//! Getting from the running firmware to new bytes: the plan, the stock and hot loads, the patched loads and the ready pair they
//! install.
//!
//! The plumbing parses the request and reads the files it names (`LoadRequest`), and lends the host's card bookkeeping for the length
//! of the call (`LoadHost`). The engine decides how the guest gets from what runs to the new image (restore a stock ready state,
//! write the changed DSP words, boot a patched MAIN on ColdFire, or install a coupled ready pair), picks the card, names the pair in
//! the snapshot store, builds and installs the runtime and reports what it did.

use super::*;

mod coupled;
mod default_card;
mod host;
mod hot;
mod initial_buttons;
mod patched;
mod patched_cold;
mod plan;
mod request;
mod request_load;
mod stock;

pub(super) use coupled::CoupledLoad;

pub use host::LoadHost;
pub use initial_buttons::{
    InitialButtons, initial_buttons_key, parse_initial_buttons, validate_initial_buttons,
};
pub use patched_cold::ColdFireLoad;
pub use plan::LoadPlan;
pub use request::{LoadOutcome, LoadRequest};
pub use request_load::MAX_SYX;

/// Where a load starts the guest from: whatever is cached (`Auto`), only the cache (`Snapshot`) or a boot (`Cold`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Auto,
    Snapshot,
    Cold,
}

impl Start {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "auto" => Some(Self::Auto),
            "snapshot" => Some(Self::Snapshot),
            "cold" => Some(Self::Cold),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Snapshot => "snapshot",
            Self::Cold => "cold",
        }
    }
}
