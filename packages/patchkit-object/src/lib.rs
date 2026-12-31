//! patchkit-object: Relocatable objects: link, compare, owners, protect, store and address maps.
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
extern crate patchkit_firmware;

pub mod addrmap;
pub mod dko;
pub mod interrupt;
pub mod keys;
pub mod link;
pub mod objdiff;
pub mod object_digest;
#[cfg(not(target_arch = "wasm32"))]
pub mod objstore;
pub mod owners;
pub mod protect;
pub(crate) use patchkit_firmware::devdata;
pub(crate) use patchkit_firmware::dsp;
pub(crate) use patchkit_firmware::error;
pub(crate) use patchkit_firmware::port;
