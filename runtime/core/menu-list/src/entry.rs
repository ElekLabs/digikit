//! One module as the list sees it.

use crate::{Busy, Category};

/// A change the user has ticked and not yet applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    None,
    Load,
    Unload,
}

/// Where the saved selection and what is loaded disagree with nothing pending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mismatch {
    None,
    /// Saved but not loaded in this boot (safe mode, or the load failed).
    NotLoaded,
    /// Loaded but not saved (a failed or not attempted unload).
    UnloadsAtRestart,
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
    pub mismatch: Mismatch,
    /// What the running apply does to it.
    pub busy: Option<Busy>,
    /// Loaded with a settings page: the right panel offers SETTINGS...
    pub settings: bool,
    /// A hard service need of the module is unmet (the scan says so only over a complete services listing): the module is not listed.
    pub unmet: bool,
    pub too_big: bool,
    /// This runtime or device does not load the file.
    pub incompatible: bool,
    /// The runtime holds it until a restart.
    pub restart: bool,
}

impl<'a> ModuleEntry<'a> {
    pub const fn new(id: &'a str, name: &'a str, category: Category) -> Self {
        ModuleEntry {
            id,
            name,
            category,
            loaded: false,
            pending: Pending::None,
            mismatch: Mismatch::None,
            busy: None,
            settings: false,
            unmet: false,
            too_big: false,
            incompatible: false,
            restart: false,
        }
    }
}
