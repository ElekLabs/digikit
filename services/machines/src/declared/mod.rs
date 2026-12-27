//! The machines of one module as the machines service takes them: the collection (`Collection`), filled from the entries of the module's declaration tables (`Collection::declare`),
//! its commit checks and its lowering (docs/plans/sdk.md 6.3).
//!
//! `Records::begin` opens the collection for module record `rec`; `Records::commit` fills it, checks it and lowers it to the records of the `register` section (kinds PARAM,
//! MACHINE, PAGE, ACTION and native page v1/v2, in this order) in two passes over the loader's `RecordSink` (`PREPARE` measures and checks, `WRITE` writes and declares the
//! voice rows). The loader gives the block to the registry walker, which calls this service's `check` and `apply`.
//!
//! An entry past the room of the collection or a field the records cannot hold is refused: the fill ends there, and the commit reports it.
//!
//! Device facts (knob positions of a machine's words, stock rows by row template, clone_of, level) come from `Profile`, read from the `rows_info` table.

mod apply_args;
mod collection;
mod collection_size;
mod commit;
mod commit_check;
mod declare;
mod lower;
mod open_collection;
mod profile;
mod voices;

pub use apply_args::*;
pub use collection::*;
pub use collection_size::*;
pub use commit_check::*;
pub use lower::*;
pub use open_collection::*;
pub use profile::*;
pub use voices::*;
