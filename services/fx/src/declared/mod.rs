//! The effects of one module as the fx service takes them (docs/plans/sdk.md 6.3): the collection (`Collection`), filled from the entries of the module's declaration tables
//! (`Collection::declare`), and its commit.
//!
//! `Records::begin` opens the collection for module record `rec`, `Records::commit` fills it and lowers it to the effect records of the `register` section in two passes over
//! the loader's `RecordSink` (`PREPARE` measures, `WRITE` writes and declares the route flags and defaults of the effects' DSP rows). The loader gives the block to the
//! registry walker, which calls this service's `check` and `apply`.
mod collection;
mod commit;
mod declare;
mod effect_record;
mod effect_rule;
mod lower;
mod open_collection;
mod row_wants;
pub use collection::*;
pub use effect_record::*;
pub use effect_rule::*;
pub use lower::*;
pub use open_collection::*;
pub use row_wants::*;
