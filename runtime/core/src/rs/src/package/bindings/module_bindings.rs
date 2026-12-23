//! `ModuleBindings`: the checked actions and default bindings of one module, as the loader read them from its image before `init`. The one way to make one is [`ModuleBindings::parse`]
//! (parse, don't validate): a value that exists has every string, callback and id checked, so nobody holds a half-read table. It owns copies, never a pointer into the module, except the
//! callback addresses that `fire` runs through the core. The directory publishes it when the module goes live and withdraws it when the module goes.

mod parse;

use super::source::Source;
use dkrt_abi::binding::{ItemId, ModuleId};
use dkrt_sdk::shortcuts::{ACTION_LABEL_BYTES, MODULE_ACTIONS, MODULE_BINDINGS};

/// One action as the module declares it: its stable id, the page it is for (0: global), its label and the callbacks (addresses inside the module's image; 0: none).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Action {
    pub(crate) item: ItemId,
    pub(crate) scope: u32,
    pub(crate) label: [u8; ACTION_LABEL_BYTES],
    pub(crate) on: u32,
    pub(crate) off: u32,
    pub(crate) arg: u32,
}

/// One default binding: the action of the same module it controls, and what controls it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct DefaultBinding {
    pub(crate) target: ItemId,
    pub(crate) source: Source,
}

const NO_ACTION: Action = Action {
    item: ItemId(0),
    scope: 0,
    label: [0; ACTION_LABEL_BYTES],
    on: 0,
    off: 0,
    arg: 0,
};
const NO_BINDING: DefaultBinding = DefaultBinding {
    target: ItemId(0),
    source: Source::new(dkrt_abi::binding::SourceKind(0), [0; 4]),
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ModuleBindings {
    module: ModuleId,
    actions: [Action; MODULE_ACTIONS as usize],
    action_count: usize,
    bindings: [DefaultBinding; MODULE_BINDINGS as usize],
    binding_count: usize,
}

impl ModuleBindings {
    /// The stable id of the module the tables belong to: the hash of its module id.
    pub(crate) fn module(&self) -> ModuleId {
        self.module
    }

    /// The actions, in table order.
    pub(crate) fn actions(&self) -> &[Action] {
        &self.actions[..self.action_count]
    }

    /// The default bindings, in table order.
    pub(crate) fn defaults(&self) -> &[DefaultBinding] {
        &self.bindings[..self.binding_count]
    }

    /// Does the module declare neither table?
    pub(crate) fn is_empty(&self) -> bool {
        self.action_count == 0 && self.binding_count == 0
    }

    pub(crate) fn action(&self, item: ItemId) -> Option<&Action> {
        self.actions().iter().find(|a| a.item == item)
    }
}

#[cfg(test)]
mod tests;
