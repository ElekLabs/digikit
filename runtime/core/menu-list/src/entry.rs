//! One module as the list sees it.

use crate::Category;

/// A change the user has ticked and not yet applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    None,
    Load,
    Unload,
}

/// The plain input of the list: the menu maps its scan entries to this.
#[derive(Clone, Copy, Debug)]
pub struct ModuleEntry<'a> {
    /// The module's identity, `author/name` as the header's name field holds it. Two authors may ship the same `name`.
    pub id: &'a str,
    /// The label shown in the list.
    pub name: &'a str,
    pub category: Category,
    pub loaded: bool,
    pub pending: Pending,
    /// A hard service need of the module is unmet (the scan says so only over a complete services listing): the module is not listed.
    pub unmet: bool,
    pub too_big: bool,
}

impl<'a> ModuleEntry<'a> {
    pub const fn new(id: &'a str, name: &'a str, category: Category) -> Self {
        ModuleEntry {
            id,
            name,
            category,
            loaded: false,
            pending: Pending::None,
            unmet: false,
            too_big: false,
        }
    }
}
