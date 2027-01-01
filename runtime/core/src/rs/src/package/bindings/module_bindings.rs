//! `ModuleBindings`: a checked view of the actions and default bindings of one module, in the module's own loaded image. The one way to make one is [`ModuleBindings::parse`] (parse, don't validate): a value that exists had
//! every string, callback, id, count and bound checked, so nobody holds a half-read table. It copies nothing: it keeps the module id and where each table is, and every accessor reads its entry from the image through the
//! same checked reads as the parse, so a module that wrote to its image since then gives no entry, never a wild address. The view reads the image, so it lives no longer than the image: the directory holds it from `hold`
//! to `withdraw`, and the loader withdraws before it frees the block.

mod entries;
mod parse;

use super::declared_action::DeclaredAction;
use super::source::Source;
use super::totals::Totals;
use crate::package::unplaced::Unplaced;
use dkheader::name_hash_bytes;
use dkrt_abi::binding::{ItemId, ModuleId, SourceKind};
use dkrt_sdk::binding_keys;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
use module_tables::{LoadedModule, Table};

/// One action as the module declares it: its stable id, the page it is for (0: global), its label and the callbacks (addresses inside the module's image; 0: none).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Action {
    pub(crate) item: ItemId,
    pub(crate) scope: u32,
    pub(crate) label: [u8; ACTION_LABEL_BYTES],
    /// Above 1: the action has the numbers 0 to `count` - 1.
    pub(crate) count: u32,
    pub(crate) on: u32,
    pub(crate) off: u32,
    pub(crate) arg: u32,
}

impl Action {
    /// The buffer a caller reads actions into.
    pub(crate) const EMPTY: Action = Action {
        item: ItemId(0),
        scope: 0,
        label: [0; ACTION_LABEL_BYTES],
        count: 0,
        on: 0,
        off: 0,
        arg: 0,
    };
}

/// One default binding as read from the image: what controls, and the id of the action of the same module it controls, hashed only when asked for.
pub(crate) struct BindingEntry<'a> {
    name: &'a [u8],
    source: Source,
}

impl BindingEntry<'_> {
    pub(crate) fn source(&self) -> Source {
        self.source
    }

    pub(crate) fn target(&self) -> ItemId {
        ItemId(name_hash_bytes(self.name))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ModuleBindings {
    module: ModuleId,
    memory: LoadedModule<Unplaced>,
    actions: Table,
    bindings: Table,
    /// The default key bindings, counted by the parse.
    keys: u32,
}

impl ModuleBindings {
    /// The stable id of the module the tables belong to: the hash of its module id.
    pub(crate) fn module(&self) -> ModuleId {
        self.module
    }

    pub(crate) fn action_count(&self) -> u32 {
        self.actions.count()
    }

    pub(crate) fn binding_count(&self) -> u32 {
        self.bindings.count()
    }

    /// Default binding `i`, read from the image.
    pub(crate) fn binding(&self, i: u32) -> Option<BindingEntry<'_>> {
        self.binding_at(i).ok()
    }

    /// What the module adds to the totals the shortcuts hold.
    pub(crate) fn totals(&self) -> Totals {
        Totals {
            actions: self.actions.count() as usize,
            keys: self.keys as usize,
        }
    }

    /// Does the module declare neither table?
    pub(crate) fn is_empty(&self) -> bool {
        self.actions.count() == 0 && self.bindings.count() == 0
    }

    /// Read the action with the id `item` into `out`: was there one that reads?
    pub(crate) fn action(&self, item: ItemId, out: &mut Action) -> bool {
        self.index_of(item)
            .is_some_and(|i| self.action_at(i, out).is_ok())
    }

    /// The action `item` with the shape of its keys, as the module declares it: the one answer to which keys it takes.
    pub(crate) fn declared(&self, item: ItemId) -> DeclaredAction {
        DeclaredAction {
            item,
            group: self.groups(item).next().is_some(),
        }
    }

    /// The key groups of the default key bindings of the action `item`. One makes it an action that takes a group.
    pub(crate) fn groups(&self, item: ItemId) -> impl Iterator<Item = u16> + '_ {
        (0..self.bindings.count())
            .filter_map(|i| self.binding(i))
            .filter(move |b| b.target() == item && b.source().kind() == SourceKind::KEY)
            .map(|b| {
                let code = b.source().code();
                u16::from_be_bytes([code[2], code[3]])
            })
            .filter(|&press| binding_keys::is_group(press))
    }

    /// The place of the first action with the id `item`.
    fn index_of(&self, item: ItemId) -> Option<u32> {
        (0..self.actions.count()).find(|&i| self.action_id(i) == Some(item))
    }

    /// The actions, in table order.
    #[cfg(test)]
    pub(crate) fn actions(&self) -> impl Iterator<Item = Action> + '_ {
        (0..self.actions.count()).filter_map(|i| {
            let mut action = Action::EMPTY;
            self.action_at(i, &mut action).ok().map(|()| action)
        })
    }

    /// The default bindings, in table order.
    #[cfg(test)]
    pub(crate) fn defaults(&self) -> impl Iterator<Item = BindingEntry<'_>> {
        (0..self.bindings.count()).filter_map(|i| self.binding(i))
    }
}

#[cfg(test)]
mod tests;
