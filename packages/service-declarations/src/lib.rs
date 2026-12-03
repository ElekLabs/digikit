//! The declarations of the service files: `declarations()` lists, for each service, the `dk_svc_declare` of the file's glue, which the runtime's assembly tests replay against the packed header table.
//!
//! `Cargo.toml` and `gen_registry.rs` are written by `patchkit gen` from the service manifests (`patchkit::service_registry`): a new service is a folder, and this crate names it without
//! a line of its own. The code here names no service. The crate has its own cargo workspace, as the service file crates it links do.
mod declaration;
#[rustfmt::skip]
mod gen_registry;

pub use declaration::{Declaration, DeclareFn};
pub use gen_registry::declarations;
