//! The host scenario suite of the runtime contract (docs/plans/extensibility.md, section 9): packages of the fixtures through the platform tables, the ledger and the lifecycle,
//! at assembly level, with no firmware, so it runs in CI. It grows with the phases: Phase 2 adds machine-like, fx-like and shortcut-like fixtures to [`World`], Phase 3 the
//! folder-proof service; a small device version of the same scenarios runs at the end.
//!
//! - `world`: [`World`], the fixture world: a `FakeCore` with the test-only RAM table `ping_rows`, a resource ledger, and the `local-ping` service started in it.
//! - `image_descriptor`: a table descriptor of a built image (`patchkit:device-images`), parsed by the runtime's parser.
//! - `image_scenarios` (tests): the flashed descriptors of a built image under the lifecycle's rules.
//! - `service_verbs` (tests): the `CoreApi::table*` verbs as a service sees them.
//! - `table_pool_scenarios` (tests): the tables as pools of the ledger: the holder's claim, a second claimant refused naming it, a stuck row lowering the limit.
//! - `ping_scenarios` (tests): the service and its consumers: claims and refusals, module reload, service reload, `Q_LIST`.
//! - `shortcuts_scenarios` (tests): the shortcuts service on the shared table `key_subscribers`: its one row from start to stop, `Q_LIST` of the bindings across a module reload.
//! - `local_count_scenarios` (tests): the folder-proof service `local-count` (a generic kind, the pool `counts`): claims, a refusal over the limit, the items given back when a consumer goes down.
//! - `lfo_scenarios` (tests): the lfo service on the platform table `lfo_waves`: sticky wave numbers over a module reload and a service reload, `Q_LIST` of the shapes.
#![deny(clippy::fn_to_numeric_cast_any)]
mod image_descriptor;
mod world;

pub use world::{PingRecipe, World, ALL_KINDS, GRACE, PINGS_LIMIT, SERVICE};

#[cfg(test)]
mod image_scenarios;
#[cfg(test)]
mod lfo_scenarios;
#[cfg(test)]
mod local_count_scenarios;
#[cfg(test)]
mod ping_scenarios;
#[cfg(test)]
mod service_verbs;
#[cfg(test)]
mod shortcuts_scenarios;
#[cfg(test)]
mod table_pool_scenarios;
