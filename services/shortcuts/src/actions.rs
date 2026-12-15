//! What modules offer: one action (`action`) and the actions of every loaded module (`action_registry`).
mod action;
mod action_registry;
pub use action::Action;
pub use action_registry::{ActionRegistry, MAX_ACTIONS};
