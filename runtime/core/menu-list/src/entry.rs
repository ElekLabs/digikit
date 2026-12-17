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
    pub name: &'a str,
    pub category: Category,
    pub loaded: bool,
    pub pending: Pending,
    pub needs_service: bool,
    pub too_big: bool,
}

impl<'a> ModuleEntry<'a> {
    pub const fn new(name: &'a str, category: Category) -> Self {
        ModuleEntry {
            name,
            category,
            loaded: false,
            pending: Pending::None,
            needs_service: false,
            too_big: false,
        }
    }
}
