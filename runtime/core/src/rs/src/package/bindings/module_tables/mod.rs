//! The generic reads of the tables a module exports from its own loaded image: an array of entries with its `_count` word, each entry starting with its own size. It knows no table by
//! name: the caller says which table it asked for. One file per noun:
//!
//! - `module_memory`: [`ModuleMemory`], the checked reads of a module's image and the lookup of its exports.
//! - `table_at`: [`TableAt`], where a table is, and `ModuleMemory::table`, the one check that a table lies whole inside the image.
//! - `table_entry`: [`TableEntry`], the fields of one entry, by the layout its size declares.
//! - `table_reason`: [`TableReason`].

mod module_memory;
mod table_at;
mod table_entry;
mod table_reason;

pub(in crate::package) use module_memory::ModuleMemory;
pub(in crate::package) use table_at::TableAt;
pub(in crate::package) use table_entry::TableEntry;
pub(in crate::package) use table_reason::TableReason;
