//! The declaration folder of the module contract, `sdk/decl/`, and the one Rust loader of it (see `decl`).

pub mod chunk;
mod decl;
mod import_order;
mod log_schema;
mod status_codes;

pub use decl::{DIR, Decl, IMPORT_ORDER, PROTO_DIR};
pub use log_schema::{LogKind, LogSchema};
