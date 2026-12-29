//! [`ActionsPanel`]: the one owner of the browser's right side panel: the actions of the module under the cursor (LOAD or UNLOAD, SETTINGS... for a module with a settings page, and INFO). The cursor on them and the open and close rules are the `SidePanel` component the
//! [`Browser`](crate::Browser)'s focus holds; the panel decides nothing about the list: a pick leaves it as an [`Action`].

/// What a row of the panel asks for, on the module under the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// LOAD or UNLOAD: the same change as YES on the row.
    Toggle,
    Settings,
    Info,
}

/// The rows, in order: the label of the first depends on the module's check, and SETTINGS... is there only for a module with a page.
const ROWS: [Action; 3] = [Action::Toggle, Action::Settings, Action::Info];

pub(crate) struct ActionsPanel {
    ticked: bool,
    settings: bool,
}

impl ActionsPanel {
    pub(crate) fn new() -> ActionsPanel {
        ActionsPanel {
            ticked: false,
            settings: false,
        }
    }

    /// Shows the actions of a module whose check is `ticked`, with SETTINGS... when `settings`.
    pub(crate) fn show(&mut self, ticked: bool, settings: bool) {
        self.ticked = ticked;
        self.settings = settings;
    }

    pub(crate) fn count(&self) -> usize {
        if self.settings {
            ROWS.len()
        } else {
            ROWS.len() - 1
        }
    }

    /// The text of row `i`, empty past the last row.
    pub(crate) fn word(&self, i: usize) -> &'static str {
        if i >= self.count() {
            return "";
        }
        // compares, not a `match`: a match over the variants may compile to a jump table, which the ColdFire image check refuses
        let action = self.action(i);
        if action == Action::Info {
            "INFO"
        } else if action == Action::Settings {
            "SETTINGS..."
        } else if self.ticked {
            "UNLOAD"
        } else {
            "LOAD"
        }
    }

    /// What YES on row `row` asks for (a row past the last is the last).
    pub(crate) fn action(&self, row: usize) -> Action {
        let row = row.min(self.count() - 1);
        // without a page, the second row is INFO
        ROWS[row + usize::from(!self.settings && row > 0)]
    }
}
