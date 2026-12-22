//! [`InfoPage`]: the one owner of the open INFO page of a module: its rows (a snapshot taken when it opened) and the scroll position on them.

use crate::info::{self, InfoFacts, InfoRow, MAX_ROWS};
use crate::ModuleEntry;
use dkcontrols::{Control, ControlEvent, ScrollAction, ScrollView, TurnCurve};

pub(crate) struct InfoPage {
    open: bool,
    rows: [InfoRow; MAX_ROWS],
    count: usize,
    /// The scroll position on the rows; the rows the screen holds come from the view's draw ([`InfoPage::set_fit`]).
    scroll: ScrollView,
}

/// What the page did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InfoStep {
    Consumed,
    Unhandled,
}

impl InfoPage {
    pub(crate) fn new() -> InfoPage {
        InfoPage {
            open: false,
            rows: [InfoRow::BLANK; MAX_ROWS],
            count: 0,
            scroll: ScrollView::new(TurnCurve::stock_list()),
        }
    }

    /// Opens on the page of `entry`, scrolled to the top. Opening again replaces the page.
    pub(crate) fn open(&mut self, entry: &ModuleEntry, facts: &InfoFacts) {
        let n = info::rows(entry, facts, &mut self.rows);
        self.count = n;
        self.scroll.set_content(n, self.scroll.fit());
        self.scroll.to_top();
        self.open = true;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn count(&self) -> usize {
        if self.open {
            self.count
        } else {
            0
        }
    }

    pub(crate) fn top(&self) -> usize {
        self.scroll.top()
    }

    /// The screen holds `fit` rows of the page (the view's layout says so on every draw).
    pub(crate) fn set_fit(&mut self, fit: usize) {
        self.scroll.set_content(self.count, fit);
    }

    /// Row `i`, or none past the last.
    pub(crate) fn row(&self, i: usize) -> Option<&InfoRow> {
        (i < self.count()).then(|| &self.rows[i])
    }

    /// One event: the keys that move the page scroll it, NO closes it. The page is modal over the list: YES, the sides and the encoder keys are taken and do nothing.
    pub(crate) fn input(&mut self, now: u32, event: &ControlEvent) -> InfoStep {
        let action = self.scroll.handle(now, event);
        if action == ScrollAction::Back {
            self.open = false;
        }
        let control = event.control();
        let modal = control == Control::Yes
            || control == Control::LevelPush
            || control == Control::Left
            || control == Control::Right
            || matches!(control, Control::EncoderClick(_));
        if action == ScrollAction::Unhandled && !modal {
            InfoStep::Unhandled
        } else {
            InfoStep::Consumed
        }
    }
}

#[cfg(test)]
mod tests;
