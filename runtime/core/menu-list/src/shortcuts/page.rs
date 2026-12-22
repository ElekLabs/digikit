//! [`ShortcutsPage`]: the one owner of the state of DIGIKIT > SHORTCUTS: the cursor on the list and what the page is doing (browsing, capturing keys, waiting for the answer to a confirm of a stock combination). The actions, their
//! keys and marks, the capture, the confirm and the changes belong to the [`BindingSource`] passed in; the page keeps none of them, so it reads the source again whenever it draws.

mod input;
mod query;

use super::{row_at, ActionId, BindingSource, PageAction, Row};
use crate::browser::{ROWS_ON_SCREEN, SENSITIVITY};
use dkcontrols::{ListCursor, TurnCurve};
use dkrt_sdk::key_pair::KeyPair;

#[cfg(test)]
mod tests;

/// What the page is doing.
#[derive(Clone, Copy, Debug)]
enum Mode {
    Browsing,
    /// Waiting for the source to report the new keys of this action.
    Capturing(ActionId),
    /// The captured keys are a stock combination and the source was asked to confirm: [`answer`](ShortcutsPage::answer) decides.
    Confirming {
        action: ActionId,
        keys: KeyPair,
    },
}

/// The page over a source of bindings. Verbs: [`input`](Self::input) for a key or the encoder, [`poll`](Self::poll) for the captured chord, [`refresh`](Self::refresh) after the source
/// changed on its own; the queries (`count`, `cursor`, `row`, `prompt`) are what the screen draws.
pub struct ShortcutsPage<S: BindingSource> {
    source: S,
    cursor: ListCursor,
    /// The action under the cursor as the page last saw it: the source may change before the page reads it again, and the cursor follows this action.
    anchor: Option<ActionId>,
    mode: Mode,
}

impl<S: BindingSource> ShortcutsPage<S> {
    /// A page on the first row of `source`'s actions.
    pub fn new(source: S) -> ShortcutsPage<S> {
        let mut page = ShortcutsPage {
            source,
            cursor: ListCursor::new(0, ROWS_ON_SCREEN, SENSITIVITY, TurnCurve::stock_list()),
            anchor: None,
            mode: Mode::Browsing,
        };
        page.refresh();
        page
    }

    /// The source, for a host that plays the other side of it (the chord the user pressed, in a test or a story).
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    /// The source changed on its own (a module came or went, keys changed elsewhere): the cursor stays on the same action, or on the nearest row when it is gone.
    pub fn refresh(&mut self) {
        self.cursor.set_count(self.count());
        if let Some(id) = self.anchor {
            if let Some(row) = (0..self.source.len())
                .find(|&i| self.source.action(i).id == id)
                .and_then(|i| self.row_of_action(i))
            {
                self.select_row(row);
            }
        } else {
            self.select_row(self.cursor.selected());
        }
        self.anchor = self.selected_action();
    }

    /// Moves the cursor to `row`, or to the nearest action when it is a header (headers are not selectable).
    fn select_row(&mut self, row: usize) {
        let len = self.source.len();
        let module = |i: usize| self.source.action(i).module;
        self.cursor.select_over(row, |r| {
            matches!(row_at(len, module, r), Some(Row::Action(_)))
        });
    }

    /// The captured chord, when the source has one: a stock combination asks the source to confirm (the answer comes through [`answer`](Self::answer)), any other becomes the action's keys. Returns whether the page changed.
    pub fn poll(&mut self) -> bool {
        let Mode::Capturing(action) = self.mode else {
            return false;
        };
        let Some(keys) = self.source.take_captured() else {
            return false;
        };
        if self.source.stock_action(&keys).is_some() {
            self.mode = Mode::Confirming { action, keys };
            self.source.confirm_stock(&keys);
        } else {
            self.save(action, keys);
        }
        true
    }

    /// The answer to the source's confirm: YES saves the captured keys, NO (or a busy confirm, which the source answers NO) drops them. Returns whether the page changed; an answer with no confirm
    /// pending changes nothing, so a repeat is harmless.
    pub fn answer(&mut self, yes: bool) -> bool {
        let Mode::Confirming { action, keys } = self.mode else {
            return false;
        };
        if yes {
            self.save(action, keys);
        } else {
            self.mode = Mode::Browsing;
        }
        true
    }

    /// The action gets `keys`, and the page goes back to the list on it.
    fn save(&mut self, action: ActionId, keys: KeyPair) {
        self.source.rebind(action, keys);
        self.mode = Mode::Browsing;
        self.refresh();
    }

    /// The action gets its default keys, and the page shows them.
    fn reset(&mut self, action: ActionId) {
        self.source.reset(action);
        self.refresh();
    }

    fn end_capture(&mut self) -> PageAction {
        self.source.cancel_capture();
        self.mode = Mode::Browsing;
        PageAction::Changed
    }
}
