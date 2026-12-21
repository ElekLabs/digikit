//! What the page shows on one row, and the prompt over the list.

use super::{ActionRow, KeyText, Marks};

/// One row as the screen draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowView<'a> {
    /// The header of a module.
    Header { module: &'a str },
    /// An action with its keys as text and its marks.
    Action {
        row: ActionRow<'a>,
        keys: KeyText,
        marks: Marks,
    },
}

/// What the page asks of the user besides the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt<'a> {
    /// The list alone.
    None,
    /// Waiting for the new keys of the action called `label`.
    Capturing { label: &'a str },
    /// The new keys are a stock combination: YES keeps them, NO drops them. `what` is what the firmware does on them.
    Confirm { what: &'a str },
}
