//! What the page shows on one row, and the line under the list.

use super::{ActionRow, KeyText, Marks, SaveRefusal};

/// One row as the screen draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowView<'a> {
    /// A module on the first level: its name, the number of its actions, and whether some of them clash.
    Module {
        name: &'a str,
        actions: usize,
        clash: bool,
    },
    /// An action on the second level with its keys as text and its marks.
    Action {
        row: ActionRow<'a>,
        keys: KeyText,
        marks: Marks,
    },
    /// A place to save to, while the page asks.
    Choice { name: &'a str },
}

/// The line under the list: what the page asks of the user while it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note<'a> {
    /// Nothing to say.
    None,
    /// Waiting for the new keys of the action called `label`.
    Capturing { label: &'a str },
    /// A capture could not start: nothing changed. Until the next key.
    NothingChanged,
    /// A change was not saved: nothing changed, or for `NotHere` not in this project. Until the next key.
    NotSaved(SaveRefusal),
    /// A change was stored in the project: it lasts once the project is saved. Until the next key.
    SaveProject,
}
