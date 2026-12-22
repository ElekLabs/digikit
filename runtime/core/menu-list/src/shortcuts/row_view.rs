//! What the page shows on one row, and the line under the list.

use super::{ActionRow, KeyText, Marks};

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
}

/// The line under the list: what the page asks of the user while it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note<'a> {
    /// Nothing to say.
    None,
    /// Waiting for the new keys of the action called `label`.
    Capturing { label: &'a str },
    /// The last change was refused: nothing changed. Until the next key.
    NothingChanged,
}
