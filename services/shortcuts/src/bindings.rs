//! The key bindings of the service: the table of all modules' bindings (`key_bindings`) and the layers that decide which keys an action has (`binding_layers`).
mod binding_layers;
mod key_bindings;
pub use binding_layers::{BindingLayers, DefaultKeys};
pub use key_bindings::{lacks_key, Added, Binding, KeyBindings, LABEL_BYTES, MAX_BINDINGS};
