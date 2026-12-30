//! The record rules of the services: `rule(owner)` is the free `validate` at the root of the service crate that owns record kinds, which `patchkit-tools records --problems` runs without a core.
//!
//! `Cargo.toml` and `gen_registry.rs` are written by `patchkit gen` from the service manifests (`patchkit::service_registry`): a new service is a folder, and this crate names it without
//! a line of its own. The code here names no service.
use dkrt_abi::service::Problem;

#[rustfmt::skip]
mod gen_registry;

pub use gen_registry::rule;

/// The rule of a service for the records of one kind: the free `validate` of its crate's `records` module. It takes the kind and the bodies of the records in file order and reports
/// each problem it finds.
pub type Rule = fn(u32, &[&[u8]], &mut dyn FnMut(Problem));
