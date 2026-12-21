//! The fixture service `local-count`, the proof that a service is a folder (docs/plans/extensibility.md section 7): a pool `counts`, one record kind `local_count_item` that claims one
//! unit of it, and a provider that counts the items its consumers hold. Nothing outside this folder names it: the `[[service]]` row, the kind tables, the record rule and the declarations
//! of its file are generated from `dks/module.toml` by `patchkit gen`.
#![no_std]

pub mod local_count;
pub mod records;
pub use records::validate;

pub use local_count::{LocalCount, POISON_KEY};
