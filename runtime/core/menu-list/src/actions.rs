//! [`ActionsPanel`]: the one owner of the browser's right side panel: the actions of the module under the cursor (LOAD or UNLOAD, and INFO) and the cursor on them. The open and close rules are dkcontrols' `SidePanel`, which the
//! [`Browser`](crate::Browser) holds for both panels; the panel decides nothing about the list: a pick leaves it as an [`Action`].

use dkcontrols::{ControlEvent, ListAction, ListCursor, TurnCurve};

const ROWS_ON_SCREEN: usize = 8;
const SENSITIVITY: i32 = 16;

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
    cursor: ListCursor,
}

impl ActionsPanel {
    pub(crate) fn new() -> ActionsPanel {
        ActionsPanel {
            ticked: false,
            cursor: ListCursor::new(
                ROWS.len(),
                ROWS_ON_SCREEN,
                SENSITIVITY,
                TurnCurve::stock_list(),
            ),
        }
    }

    /// Shows the actions of a module whose check is `ticked`, the cursor on the first.
    pub(crate) fn show(&mut self, ticked: bool) {
        self.ticked = ticked;
        self.cursor.select(0);
    }

    pub(crate) fn count(&self) -> usize {
        ROWS.len()
    }

    pub(crate) fn selected(&self) -> usize {
        self.cursor.selected()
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

    /// One event at the block clock reading `now`: `Some` of the action a YES chose, or the list answer the event gets otherwise.
    pub(crate) fn input(&mut self, now: u32, event: &ControlEvent) -> Step {
        let action = self.cursor.handle(now, event);
        if action == ListAction::Unhandled {
            Step::Unhandled
        } else if let ListAction::Picked(row) = action {
            Step::Do(ROWS[row.min(ROWS.len() - 1)])
        } else {
            Step::Consumed
        }
    }
}

/// What the panel did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Consumed,
    Unhandled,
    Do(Action),
}
