//! Reading the tables a module declares (docs/design/parameter-table.md): the one reader of the packer and of the runtime's loader. Every read is checked against the module's image and no
//! module code runs. The crate reads; the caller judges (limits of a table, the least an entry has, what a field may hold), so it knows no table and no service.
//!
//! One entry reads by itself ([`Entry`]: its size, a checked code address, an optional text); a [`Table`] is that part plus the count.
//!
//! - `memory`: [`Memory`], how a module is read. Its two adapters own the bounds and alignment of their image:
//!   - `packed_image`: [`PackedImage`], a linked image and its relocations, at pack time.
//!   - `loaded_module`: [`LoadedModule`], a module in the device's memory, placed or still staged; `relocations`: [`Relocations`], what a staged one has left to apply.
//! - `fault`: [`Fault`], why a read did not give a value.
//! - `entry`: [`Entry`]. `table`: [`Table`]. `table_fault`: [`TableFault`].
//!
//! What a module declares (the layouts of `[limits.module_declaration]`, `dkrt_sdk::declaration`):
//!
//! - `declaration`: [`Declaration`], its four tables. `identity`, `machine_def`, `effect_def`, `parameter_def`, `page_def`: one entry of each.
//! - `declared_module`: [`DeclaredModule`], a placed module with its exports, as a service reads it at a commit; `declared_table`: where a table of one kind is in it.
//! - `check`: [`check`], the one judgement of a whole declaration. `problem`: [`Problem`], what it refuses.
//! - `id_list`: [`id_change`], the ids a module committed against the ids it declares.

#![cfg_attr(not(test), no_std)]

mod check;
mod declaration;
mod declared_module;
mod declared_table;
mod effect_def;
mod entry;
mod fault;
mod id_list;
mod identity;
mod loaded_module;
mod machine_def;
mod memory;
mod packed_image;
mod page_def;
mod parameter_def;
mod problem;
mod relocations;
mod table;
mod table_fault;

pub use check::check;
pub use declaration::Declaration;
pub use declared_module::DeclaredModule;
pub use effect_def::EffectDef;
pub use entry::Entry;
pub use fault::Fault;
pub use id_list::{id_change, DeclaredId, IdChange, IdKind};
pub use identity::Identity;
pub use loaded_module::LoadedModule;
pub use machine_def::MachineDef;
pub use memory::Memory;
pub use packed_image::PackedImage;
pub use page_def::{Bind, PageDef};
pub use parameter_def::ParameterDef;
pub use problem::{Problem, Rule, TableKind};
pub use relocations::{Placed, Relocations};
pub use table::Table;
pub use table_fault::TableFault;
