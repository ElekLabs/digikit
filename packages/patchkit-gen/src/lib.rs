//! patchkit-gen: The files `patchkit gen` writes from device data and module manifests.
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
extern crate patchkit_firmware;

#[cfg(not(target_arch = "wasm32"))]
pub mod budget_cli;
#[cfg(not(target_arch = "wasm32"))]
pub mod chaingen;
pub mod devgen;
#[cfg(not(target_arch = "wasm32"))]
pub mod exportgen;
#[cfg(not(target_arch = "wasm32"))]
pub mod hookgen;
#[cfg(not(target_arch = "wasm32"))]
pub mod interruptgen;
mod led_table;
pub mod modgen;
mod peer_wire;
#[cfg(not(target_arch = "wasm32"))]
pub mod row_layout;
#[cfg(not(target_arch = "wasm32"))]
mod topology_file;
mod track_facts;
mod track_names;
#[cfg(not(target_arch = "wasm32"))]
pub mod versiongen;
pub(crate) use patchkit_contract::sdkgen;
pub(crate) use patchkit_contract::stock_keys;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use patchkit_firmware::chain_numbers;
pub(crate) use patchkit_firmware::devdata;
pub(crate) use patchkit_firmware::error;
pub(crate) use patchkit_module::module;
pub(crate) use patchkit_module::register;
pub(crate) use patchkit_module::typed;
