//! The signal chain model of a device (docs/plans/signal-chain-model.md).
//!
//! A [`Chain`] is the ordered stages of a device's stock signal path, the buses between them, the [`Site`]s where digikit may take over a
//! stage, and the effect [`Slots`]. A [`Planner`] decides, as a pure function, where an effect runs: a [`Placement`] or a [`Refusal`].
//! The model holds no addresses (a site names a firmware anchor, `ports/` resolves it), no device names and does no I/O. It is `no_std`
//! with no allocation; the `std` feature adds the loader of the `[chain]` table of a device file and the renderer of the constant table
//! that a device-side crate links.

#![cfg_attr(not(feature = "std"), no_std)]

mod build_error;
mod bus;
mod chain;
mod placement;
mod planner;
mod reach;
mod refusal;
mod route;
mod site;
mod slots;
mod stage;
mod used;
mod wish;

#[cfg(feature = "std")]
mod load;
mod part;
#[cfg(feature = "std")]
mod render;

pub use build_error::BuildError;
pub use bus::{Bus, Format, Layout};
pub use chain::{Chain, MAX_BUSES, MAX_SITES, MAX_STAGES};
pub use part::{Part, PartError, check_parts};
pub use placement::Placement;
pub use planner::Planner;
pub use reach::Reach;
pub use refusal::Refusal;
pub use route::Route;
pub use site::{Context, Site};
pub use slots::{MAX_SLOTS, Slots};
pub use stage::{Cpu, Stage};
pub use used::Used;
pub use wish::Wish;

#[cfg(feature = "std")]
pub use load::{ChainData, LoadError};
