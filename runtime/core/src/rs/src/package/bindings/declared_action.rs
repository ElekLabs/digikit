//! [`DeclaredAction`]: an action as the readers of the user's changes know it. The module's declaration owns the shape of its keys (one key or a key group), so a saved entry of the
//! other shape is no choice of the user's.

use dkrt_abi::binding::ItemId;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct DeclaredAction {
    pub(crate) item: ItemId,
    /// A default key binding of the action has a key group (`ModuleBindings::takes_group`).
    pub(crate) group: bool,
}
