//! `digi-control`: the host-agnostic emulator controller and the control
//! protocol (`docs/design/emulator-control.md`).
//!
//! - [`proto`]: JSON-RPC messages, error codes, parameter access (no I/O).
//! - [`controller`]: the owner thread of the coupled runtime, the webview
//!   command set, jobs, run modes, `firmware.load` and its injection paths.
//! - [`dispatch`]: one request object in, one response out; any transport
//!   (the Unix socket here, a worker's `postMessage` later) feeds it.
//! - [`server`] (feature `server`, unix): the socket listener and the
//!   discovery file.
//! - [`load`]: the live CPU meters behind `status.load`.
//! - [`events`], [`cli`]: event fan-out and the shared command line.
//! - the guest (`Engine`, [`firmware`], [`runtime_patch`], [`sharc_profile`]) is the `digi-engine` crate.

pub mod cardmirror;
pub mod cli;
pub mod controller;
pub mod devicefolders;
pub mod dispatch;
pub mod events;
pub mod health;
pub mod lifecycle;
pub mod load;
pub mod proto;
#[cfg(all(feature = "server", unix))]
pub mod server;
#[cfg(feature = "sharc")]
pub mod sharc_tier_report;
pub mod snapshot_store;

// The guest lives in `digi-engine`; its analysis and patch modules stay reachable under this crate for the hosts.
use digi_engine as engine;
pub use digi_engine::{cards, firmware, runtime_patch, sharc_profile};

pub use controller::{
    AudioResolver, CardSource, Command, Config, Handle, JsonReply, Mode, Reply, ScenarioSetup,
    load_scenario, spawn,
};
pub use devicefolders::DeviceFoldersConfig;
pub use events::Events;
pub use proto::{RpcError, RpcResult, SCHEMA_VERSION};
