//! patchkit-tools: the host commands of patchkit that shape no device byte (docs/plans/narrow-device-deps.md).
//!
//! The program `patchkit` holds what a device test runs (apply, pack, build, objects, the port files). What is here reads, checks and reports:
//! the size gate, the structure check of a service, the catalog and SDK-surface checks, the card store dump, `flash`, and the record rules.
//! Cargo keeps this package out of the dependency file of `patchkit`, which is the key of the device tests that run it, so an edit here moves
//! no device key. No package may depend on this one.

#[macro_use]
extern crate patchkit_firmware;

pub mod catalog_check;
pub mod coverage_cli;
#[cfg(feature = "midi")]
pub mod flash_cli;
pub mod flash_floor;
pub mod flashed;
pub mod record_rules;
pub mod records_check;
pub mod resident;
pub mod size_budget;
pub mod size_cli;
pub mod storedump;
pub mod svccheck;
pub mod uses;
pub mod wire_cli;
pub mod workbench_cli;
