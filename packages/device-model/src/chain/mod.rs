//! The signal chain of a device (docs/plans/signal-chain-model.md).
//!
//! A [`Chain`] is the ordered stages of a device's stock signal path, the buses between them, the [`Site`]s where digikit may take over a
//! stage, and the effect [`Slots`]. A [`Planner`] decides, as a pure function, where an effect runs: a [`Placement`] or a [`Refusal`].
//! A site names a firmware anchor, never an address.

mod build_error;
mod bus;
#[allow(clippy::module_inception)]
mod chain;
mod cost_group;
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
#[cfg(feature = "std")]
mod render;

pub use build_error::BuildError;
pub use bus::{Bus, Format, Layout};
pub use chain::{Chain, MAX_BUSES, MAX_SITES, MAX_STAGES};
pub use cost_group::{CostGroup, CostGroupError, CostShare, check_cost_groups};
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
