//! Reading the tables a module declares (docs/design/parameter-table.md): the one reader of the packer and of the runtime's loader. Every read is checked against the module's image and no
//! module code runs. The crate reads; the caller judges (limits of a table, the least an entry has, what a field may hold), so it knows no table and no service.
//!
//! One entry reads by itself ([`Entry`]: its size, a checked code address, an optional text); a [`Table`] is that part plus the count.
//!
//! - `memory`: [`Memory`], how a module is read. Its two adapters own the bounds and alignment of their image:
//!   - `packed_image`: [`PackedImage`], a linked image and its relocations, at pack time.
//!   - `loaded_module`: [`LoadedModule`], a module in the device's memory, placed or still staged; `relocations`: [`Relocations`], what a staged one has left to apply.
//! - `fault`: [`Fault`], why a read did not give a value.
//! - `entry`: [`Entry`]. `table`: [`Table`]. `table_fault`: [`TableFault`]. `record_sizes`: [`RecordSizes`], the entry sizes that SDKs have given out.
//!
//! What a module declares (the layouts of `[limits.module_declaration]`, `dkrt_sdk::declaration`):
//!
//! - `row`: `Row`, the one reader of an entry's words, by the field list of its table.
//! - `declaration`: [`Declaration`], its four tables. `identity`, `machine_def`, `effect_def`, `parameter_def`, `page_def`: one entry of each.
//! - `module_declaration` (feature `entries`): [`ModuleDeclaration`], the tables of a placed or staged module decoded into the entries of `dkrt_abi::declared`, with only the checks that protect the
//!   device; [`Wanted`], an entry asked for; [`Parts`], what a holder keeps; [`Refusal`] and [`Reason`], what it refuses.
//! - `page_kind`: whether an entry of the page table is a canvas page or the texts of a knob page, for the check and the device's read.
//! - `check`: [`check`], the one judgement of a whole declaration. `problem`: [`Problem`], what it refuses.
//! - `id_list`: [`id_change`], the ids a module committed against the ids it declares.

#![cfg_attr(not(test), no_std)]

mod check;
mod declaration;
mod effect_def;
mod entry;
mod fault;
mod id_list;
mod identity;
mod loaded_module;
mod machine_def;
mod memory;
#[cfg(feature = "entries")]
mod module_declaration;
mod packed_image;
mod page_def;
mod page_kind;
mod parameter_def;
mod problem;
mod record_sizes;
#[cfg(feature = "entries")]
mod refusal;
mod relocations;
mod row;
mod table;
mod table_fault;

pub use check::check;
pub use declaration::Declaration;
pub use effect_def::EffectDef;
pub use entry::Entry;
pub use fault::Fault;
pub use id_list::{id_change, DeclaredId, IdChange, IdKind};
pub use identity::Identity;
pub use loaded_module::LoadedModule;
pub use machine_def::MachineDef;
pub use memory::Memory;
#[cfg(feature = "entries")]
pub use module_declaration::{ModuleDeclaration, Parts, Wanted};
pub use packed_image::PackedImage;
pub use page_def::{Bind, PageDef};
pub use parameter_def::ParameterDef;
pub use problem::{Problem, Rule, TableKind};
pub use record_sizes::RecordSizes;
#[cfg(feature = "entries")]
pub use refusal::{Reason, Refusal};
pub use relocations::{Placed, Relocations};
pub use table::Table;
pub use table_fault::TableFault;
