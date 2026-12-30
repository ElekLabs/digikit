//! `patchkit-tools flash-floor`: the flashed part cannot change without a declaration (docs/DEVELOPMENT.md "When the flashed part changes").
//!
//! The record of each device (`[flash.DEVICE]` of sdk/decl/runtime.toml, `patchkit_contract::flash_floor`) holds the hash of its flashed part
//! without the core's identity record. `check` fails when the built flashed part has another hash, until `declare` says what the change means:
//! needed (the floor becomes this version), offered (a text for users) or silent. The built objects only: no firmware, no toolchain.

mod change;
mod object_digest;
mod part_hash;
mod run;

pub use run::run;
