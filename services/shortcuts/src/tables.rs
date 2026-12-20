//! The tables a content module declares: its actions and default key bindings, read when it attaches from the loaded module, found through the module's exports. `ModuleMemory`
//! is the one reader of the module's image: it refuses an address outside it.
mod module_exports;
mod module_key_binding;
mod module_memory;
mod module_tables;
pub use module_key_binding::ModuleKeyBinding;
pub use module_tables::ModuleTables;
