//! `ModuleBindings`: a checked view of the actions and default bindings of one module, in the module's own loaded image. The one way to make one is [`ModuleBindings::parse`] (parse, don't validate): a value that exists had
//! every string, callback, id, count and bound checked, so nobody holds a half-read table. It copies nothing: it keeps the module id and where each table is, and every accessor reads its entry from the image through the
//! same checked reads as the parse, so a module that wrote to its image since then gives no entry, never a wild address. The view reads the image, so it lives no longer than the image: the directory holds it from `hold`
//! to `withdraw`, and the loader withdraws before it frees the block.

mod entries;
mod parse;

use super::module_memory::ModuleMemory;
use super::source::Source;
use dkheader::name_hash_bytes;
use dkrt_abi::binding::{ItemId, ModuleId};
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;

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

/// One default binding as read from the image: what controls, and the id of the action of the same module it controls, hashed only when asked for.
pub(crate) struct BindingEntry {
    name: [u8; entries::NAME_MAX],
    len: usize,
    source: Source,
}

impl BindingEntry {
    pub(crate) fn source(&self) -> Source {
        self.source
    }

    pub(crate) fn target(&self) -> ItemId {
        ItemId(name_hash_bytes(&self.name[..self.len]))
    }
}

/// Where a table is: the address of its first entry, the stride (the `size` of the first entry) and the count. A count of 0 is no table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct TableAt {
    first: u32,
    stride: u32,
    count: u8,
}

impl TableAt {
    const NONE: TableAt = TableAt {
        first: 0,
        stride: 0,
        count: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ModuleBindings {
    module: ModuleId,
    memory: ModuleMemory,
    actions: TableAt,
    bindings: TableAt,
}

impl ModuleBindings {
    /// The stable id of the module the tables belong to: the hash of its module id.
    pub(crate) fn module(&self) -> ModuleId {
        self.module
    }

    /// The actions, in table order, each read from the image.
    pub(crate) fn actions(&self) -> impl Iterator<Item = Action> + '_ {
        (0..u32::from(self.actions.count)).filter_map(|i| self.action_at(i).ok())
    }

    /// The default bindings, in table order, each read from the image.
    pub(crate) fn defaults(&self) -> impl Iterator<Item = BindingEntry> + '_ {
        (0..u32::from(self.bindings.count)).filter_map(|i| self.binding_at(i).ok())
    }

    /// Does the module declare neither table?
    pub(crate) fn is_empty(&self) -> bool {
        self.actions.count == 0 && self.bindings.count == 0
    }

    /// The action with the id `item`.
    pub(crate) fn action(&self, item: ItemId) -> Option<Action> {
        let i = (0..u32::from(self.actions.count)).find(|&i| self.action_id(i) == Some(item))?;
        self.action_at(i).ok()
    }
}

#[cfg(test)]
mod tests;
