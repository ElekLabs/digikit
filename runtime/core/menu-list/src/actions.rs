//! [`ActionsPanel`]: the one owner of the browser's right side panel: the actions of the module under the cursor (LOAD or UNLOAD, and INFO). The cursor on them and the open and close rules are the `SidePanel` component the
//! [`Browser`](crate::Browser)'s focus holds; the panel decides nothing about the list: a pick leaves it as an [`Action`].

/// What a row of the panel asks for, on the module under the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// LOAD or UNLOAD: the same change as YES on the row.
    Toggle,
    Info,
}

/// The rows, in order: the label of the first depends on the module's check.
const ROWS: [Action; 2] = [Action::Toggle, Action::Info];

pub(crate) struct ActionsPanel {
    ticked: bool,
}

impl ActionsPanel {
    pub(crate) fn new() -> ActionsPanel {
        ActionsPanel { ticked: false }
    }

    /// Shows the actions of a module whose check is `ticked`.
    pub(crate) fn show(&mut self, ticked: bool) {
        self.ticked = ticked;
    }

    pub(crate) fn count(&self) -> usize {
        ROWS.len()
    }

    /// The text of row `i`, empty past the last row.
    pub(crate) fn word(&self, i: usize) -> &'static str {
        // compares, not a `match`: a match over the variants may compile to a jump table, which the ColdFire image check refuses
        let Some(action) = ROWS.get(i) else {
            return "";
        };
        if *action == Action::Info {
            "INFO"
        } else if self.ticked {
            "UNLOAD"
        } else {
            "LOAD"
        }
    }

    /// What YES on row `row` asks for (a row past the last is the last).
    pub(crate) fn action(&self, row: usize) -> Action {
        ROWS[row.min(ROWS.len() - 1)]
    }
}
