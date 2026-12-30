//! `patchkit-tools flash-floor`: the flashed part cannot change without a declaration (docs/DEVELOPMENT.md "When the flashed part changes").
//!
//! The record of each device (`[flash.DEVICE]` of sdk/decl/runtime.toml, `patchkit_contract::flash_floor`) holds the hash of its flashed part
//! without the core's identity record. `check` fails when the built flashed part has another hash, until `declare` says what the change means:
//! needed (older cores need a flash: the core revision rises) or silent. The built objects; the images where the stock firmware is.

mod change;
mod image_hash;
mod object_digest;
mod part_hash;
mod run;

pub use run::run;
