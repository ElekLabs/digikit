//! `SaveRefusal`: why a change of the user's bindings was not saved. A refused change leaves everything as it was, but for `NotHere`. The page shows each reason in words.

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
    /// The keys are a stock combination and the question about it could not be asked: another dialog is open.
    DialogOpen,
    /// The one change that is half made: every project has the new keys, and this one keeps its own.
    NotHere,
}
