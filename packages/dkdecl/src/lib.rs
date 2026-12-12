//! The declaration folder of the module contract, `sdk/decl/`, and the one Rust loader of it (see `decl`).

pub mod chunk;
mod decl;

pub use decl::{DIR, Decl, IMPORT_ORDER};
