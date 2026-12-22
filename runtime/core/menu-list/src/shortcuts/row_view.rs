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

/// The line under the list: what the page says about the selected row, or asks of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note<'a> {
    /// Nothing to say.
    None,
    /// The selected module has actions whose keys another module holds.
    SomeClash,
    /// The keys are held by this module (first in load order), so the action does not fire.
    TakenBy(&'a str),
    /// The keys are a stock combination; this is what the firmware does on them.
    Stock(&'a str),
    /// The action works on one page only.
    PageOnly,
    /// The keys are the user's; FUNC+NO gives the default back.
    Changed,
    /// Waiting for the new keys of the action called `label`.
    Capturing { label: &'a str },
}
