//! The key bindings of the service: the one table derived from the core's binding list (`key_bindings`), and its rebuild when the list's revision moved (`key_bindings/refresh.rs`).
mod key_bindings;
pub use key_bindings::{lacks_key, Added, Binding, ChordCheck, Clash, KeyBindings, MAX_BINDINGS};
