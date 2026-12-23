//! [`InfoPage`]: the rows of the INFO page of a module (a snapshot taken when it opened).

use crate::info::{self, InfoFacts, InfoRow, MAX_ROWS};
use crate::ModuleEntry;

/// The rows of an INFO page of a module, a snapshot taken when it opened. Whether it is open and where the page is scrolled are the focus's: the browser's `ScrollView` component.
pub(crate) struct InfoPage {
    rows: [InfoRow; MAX_ROWS],
    count: usize,
}

impl InfoPage {
    pub(crate) fn new() -> InfoPage {
        InfoPage {
            rows: [InfoRow::BLANK; MAX_ROWS],
            count: 0,
        }
    }

    /// Takes the page of `entry`; the rows now. Opening again replaces the page.
    pub(crate) fn open(&mut self, entry: &ModuleEntry, facts: &InfoFacts) {
        self.count = info::rows(entry, facts, &mut self.rows);
    }

    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// Row `i`, or none past the last.
    pub(crate) fn row(&self, i: usize) -> Option<&InfoRow> {
        (i < self.count).then(|| &self.rows[i])
    }
}
