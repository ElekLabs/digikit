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

#![cfg_attr(not(test), no_std)]

mod entry;
mod fault;
mod loaded_module;
mod memory;
mod packed_image;
mod relocations;
mod table;
mod table_fault;

pub use entry::Entry;
pub use fault::Fault;
pub use loaded_module::LoadedModule;
pub use memory::Memory;
pub use packed_image::PackedImage;
pub use relocations::Relocations;
pub use table::Table;
pub use table_fault::TableFault;
