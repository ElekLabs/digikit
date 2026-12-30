//! `patchkit-tools core-list`: the flashed part cannot change without a declaration (docs/DEVELOPMENT.md "When the flashed part changes").
//!
//! The record of each device (`[cores.DEVICE]` of sdk/decl/runtime.toml, `patchkit_contract::core_list`) lists the cores that today's system
//! package runs on. `check` fails when today's core is not in it, until `declare` says what the change means. A machine with no stock
//! firmware cannot name a core: it compares the hash of the flashed part's inputs.

mod change;
mod part_hash;
mod run;

pub use run::run;
