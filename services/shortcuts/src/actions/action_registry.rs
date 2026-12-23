//! `ActionRegistry`: the actions of every loaded module. A module's actions come when it attaches and go when it detaches; an input (the key bindings today, a MIDI mapping later)
//! finds an action by its module and id.
use super::Action;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_TABLE_FULL;

/// Actions the registry holds, all modules together: two modules that declare the most (`[limits.module_shortcuts] module_actions` of sdk/decl), as the binding table holds two modules' most
/// (`shortcut_bindings` is twice `module_key_bindings`).
pub const MAX_ACTIONS: usize = 2 * dkrt_sdk::shortcuts::MODULE_ACTIONS as usize;

/// The actions in the order they were registered. All-zero bytes are the empty registry.
pub struct ActionRegistry {
    items: [Action; MAX_ACTIONS],
}

impl ActionRegistry {
    pub const fn new() -> ActionRegistry {
        ActionRegistry {
            items: [Action::free(); MAX_ACTIONS],
        }
    }

    /// Keep `action` (its owner is not 0); `E_TABLE_FULL` when there is no room, and the action is not kept.
    pub fn register(&mut self, action: Action) -> Result<(), Status> {
        match self.items.iter_mut().find(|a| a.owner() == 0) {
            Some(free) => {
                *free = action;
                Ok(())
            }
            None => Err(E_TABLE_FULL),
        }
    }

    /// Drop every action of `owner`.
    pub fn remove(&mut self, owner: u8) {
        for a in self.items.iter_mut().filter(|a| a.owner() == owner) {
            *a = Action::free();
        }
    }

    /// The action `id` (the hash of its id) of module `owner`.
    pub fn find(&self, owner: u8, id: u32) -> Option<&Action> {
        self.items
            .iter()
            .find(|a| a.owner() != 0 && a.owner() == owner && a.id() == id)
    }

    /// The action `id` of module `owner` has a key group as its default binding (`Action::grouped`); nothing for an action that is not registered.
    pub fn mark_grouped(&mut self, owner: u8, id: u32) {
        if let Some(a) = self
            .items
            .iter_mut()
            .find(|a| a.owner() != 0 && a.owner() == owner && a.id() == id)
        {
            *a = a.grouped();
        }
    }

    /// The actions of all modules, in the order they were registered.
    pub fn iter(&self) -> impl Iterator<Item = &Action> {
        self.items.iter().filter(|a| a.owner() != 0)
    }

    /// Actions of all modules.
    pub fn len(&self) -> usize {
        self.items.iter().filter(|a| a.owner() != 0).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for ActionRegistry {
    fn default() -> Self {
        Self::new()
    }
}
