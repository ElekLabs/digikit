//! [`InfoPage`]: the one owner of the open INFO page of a module: its rows (a snapshot taken when it opened) and the scroll position on them.

use crate::info::{self, InfoFacts, InfoRow, MAX_ROWS};
use crate::ModuleEntry;
use dkcontrols::{ControlEvent, ListAction, ListCursor, TurnCurve};

/// The rows the page shows at once: the fewest the view's canvas has beside the title (the view draws no more, so a row the cursor reaches is a row on the screen).
pub const ROWS_ON_SCREEN: usize = 5;
const SENSITIVITY: i32 = 16;

pub(crate) struct InfoPage {
    open: bool,
    rows: [InfoRow; MAX_ROWS],
    cursor: ListCursor,
}

/// What the page did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InfoStep {
    Consumed,
    Unhandled,
    /// NO: the page is closed.
    Closed,
}

impl InfoPage {
    pub(crate) fn new() -> InfoPage {
        InfoPage {
            open: false,
            rows: [InfoRow::BLANK; MAX_ROWS],
            cursor: ListCursor::new(0, ROWS_ON_SCREEN, SENSITIVITY, TurnCurve::stock_list()),
        }
    }

    /// Opens on the page of `entry`, scrolled to the top. Opening again replaces the page.
    pub(crate) fn open(&mut self, entry: &ModuleEntry, facts: &InfoFacts) {
        let n = info::rows(entry, facts, &mut self.rows);
        self.cursor.set_count(n);
        self.cursor.select(0);
        self.open = true;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn count(&self) -> usize {
        if self.open {
            self.cursor.count()
        } else {
            0
        }
    }

    pub(crate) fn top(&self) -> usize {
        self.cursor.top()
    }

    /// Row `i`, or none past the last.
    pub(crate) fn row(&self, i: usize) -> Option<&InfoRow> {
        (i < self.count()).then(|| &self.rows[i])
    }

    /// One event: the keys that move the page scroll it, NO closes it, YES and the arrows to the sides are taken and do nothing.
    pub(crate) fn input(&mut self, now: u32, event: &ControlEvent) -> InfoStep {
        let action = self.cursor.handle(now, event);
        if action == ListAction::Unhandled {
            InfoStep::Unhandled
        } else if action == ListAction::Back {
            self.open = false;
            InfoStep::Closed
        } else {
            InfoStep::Consumed
        }
    }
}
