//! patchkit-module: Manifests, the module library, typed sections, the packed file (`.dkm`) and the system package.
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
extern crate patchkit_firmware;

pub mod built_from;
pub mod dkm;
pub mod dkm_identity;
pub mod dkmdsp;
pub mod dkmod;
pub mod dkmsynth;
pub mod feel_model;
pub mod fwgen;
pub mod header_decode;
pub(crate) mod image_reader;
pub mod key_binding_stock;
pub mod major3;
pub mod module;
pub mod module_identity;
pub mod module_menu_row;
pub mod module_shortcuts;
pub mod module_summary;
pub mod pack;
pub mod packed_declaration;
pub(crate) mod packed_table;
pub mod peer_voice;
pub mod platform_needs;
pub mod prim;
pub mod register;
pub mod relocator;
pub mod resident;
mod sample_client;
pub mod service_takes;
#[cfg(not(target_arch = "wasm32"))]
pub mod services;
pub mod syspkg;
pub mod typed;
pub(crate) use patchkit_build::build;
pub(crate) use patchkit_contract::declaration_feature;
pub(crate) use patchkit_contract::expr;
pub(crate) use patchkit_contract::fwnames;
pub(crate) use patchkit_contract::platform_tables;
pub(crate) use patchkit_contract::registration_floor;
pub(crate) use patchkit_contract::sdkgen;
pub(crate) use patchkit_contract::service_decl;
pub(crate) use patchkit_contract::service_pools;
pub(crate) use patchkit_contract::stock_keys;
pub(crate) use patchkit_firmware::Result;
pub(crate) use patchkit_firmware::devdata;
pub(crate) use patchkit_firmware::dsp;
pub(crate) use patchkit_firmware::error;
pub(crate) use patchkit_firmware::port;
pub(crate) use patchkit_object::addrmap;
pub(crate) use patchkit_object::dko;
pub(crate) use patchkit_object::link;
pub(crate) use patchkit_object::protect;
