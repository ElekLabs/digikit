//! patchkit-apply: Patch apply, verify, preflight, flash and the port file of a stock image.
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
extern crate patchkit_firmware;

pub mod apply;
pub mod core_name;
pub mod dspscan;
pub mod explain;
pub mod fit;
#[cfg(not(target_arch = "wasm32"))]
pub mod fixture_card;
pub mod flash;
pub mod imageid;
pub mod live;
pub mod portfile;
pub mod preflight;
pub mod resident;
pub mod ship_map;
pub mod verify;
pub(crate) use patchkit_build::build;
pub(crate) use patchkit_contract::expr;
pub(crate) use patchkit_contract::fwnames;
pub(crate) use patchkit_contract::platform_tables;
pub(crate) use patchkit_contract::sdkgen;
pub(crate) use patchkit_contract::tail_text;
pub(crate) use patchkit_firmware::Result;
pub(crate) use patchkit_firmware::aplib;
pub(crate) use patchkit_firmware::boot_fill;
pub(crate) use patchkit_firmware::bootrom;
pub(crate) use patchkit_firmware::devdata;
pub(crate) use patchkit_firmware::dsp;
pub(crate) use patchkit_firmware::error;
pub(crate) use patchkit_firmware::firmware;
pub(crate) use patchkit_firmware::flash_rpc;
pub(crate) use patchkit_firmware::port;
pub(crate) use patchkit_firmware::record;
pub(crate) use patchkit_firmware::syx;
pub(crate) use patchkit_module::dkm;
pub(crate) use patchkit_module::fwgen;
pub(crate) use patchkit_module::module;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use patchkit_module::pack;
pub(crate) use patchkit_module::prim;
pub(crate) use patchkit_module::relocator;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use patchkit_module::services;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use patchkit_module::syspkg;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use patchkit_module::typed;
pub(crate) use patchkit_object::addrmap;
pub(crate) use patchkit_object::dko;
pub(crate) use patchkit_object::link;
