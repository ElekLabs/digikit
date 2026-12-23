//! patchkit-build: Module sources to objects: ColdFire C, asm and Rust, SHARC+ and the wire schema.
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
extern crate patchkit_firmware;

pub mod build;
pub(crate) use patchkit_contract::sdkgen;
pub(crate) use patchkit_firmware::dsp;
pub(crate) use patchkit_firmware::error;
pub(crate) use patchkit_object::addrmap;
pub(crate) use patchkit_object::dko;
pub(crate) use patchkit_object::keys;
pub(crate) use patchkit_object::link;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use patchkit_object::objstore;
