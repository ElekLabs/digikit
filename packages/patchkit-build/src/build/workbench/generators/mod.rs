//! The generators of a module (`generators/<name>/`, docs/plans/sequencer-change.md 12.9). Each folder holds a `generator.toml` (name, label,
//! description) and either the author's `generate.c`, with up to four parameters in the toml, or a `generate.gen` script, which declares its
//! params itself. `Generators` is the checked set, found by convention; the C (the typed parameters, one wrapper and the table) and the
//! TypeScript the workbench page reads are made from it.

mod c_limits;
mod c_params;
mod c_table;
mod c_wrapper;
mod declaration;
mod generator;
mod limits;
mod param;
mod script;
mod set;
mod text;
mod ts_schema;

pub(super) use set::Generators;
