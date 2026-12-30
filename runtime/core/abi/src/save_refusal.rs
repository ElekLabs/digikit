//! `SaveRefusal`: why a change of the user's bindings was not saved. A refused change leaves everything as it was, but for `NotHere`. The page shows each reason in words.

use dkrt_sdk::proto::{E_SET_FULL, E_SET_NO_PROJECT, E_SET_OFF, E_SET_PARTIAL};
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RUNTIME, E_TABLE_FULL};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveRefusal {
    /// The change is for this project and there is none to hold it.
    NoProject,
    /// The settings have no room for it (the record of the card, the project's file, or the entries of one module).
    NoRoom,
    /// The module or its action is gone.
    ModuleGone,
    /// The saved value is in a form of a newer runtime: it is kept as it is.
    Newer,
    /// The loaded modules would have more key bindings than the shortcuts hold.
    ShortcutsFull,
    /// The settings store did not take it (no card, or a failed store).
    Store,
    /// The one change that is half made: every project has the new keys, and this one keeps its own.
    NotHere,
    /// The keys are a key group for an action that takes one key, or one key for an action that takes a group.
    Shape,
}

/// The status of each reason, in the order of the variants. A table, not a `match`: a match over them compiles to a jump table in the code section, which the ColdFire image check
/// refuses.
const STATUSES: [i32; 8] = [
    E_SET_NO_PROJECT,
    E_SET_FULL,
    E_NOT_FOUND,
    // the saved value is one of a newer runtime
    E_RUNTIME,
    E_TABLE_FULL,
    E_SET_OFF,
    E_SET_PARTIAL,
    E_CONTRACT,
];

impl SaveRefusal {
    /// The status a module's call gives for it (`dk_bindings_rebind`): one for each reason, so that a page can show its text.
    pub fn status(self) -> i32 {
        STATUSES[self as usize]
    }
}

#[cfg(test)]
mod tests;
