//! What the screen reads from the page.

use super::{Mode, ShortcutsPage};
use crate::shortcuts::{
    row_at, row_count, row_of, ActionId, ActionRow, BindingSource, KeyText, Marks, Prompt, Row,
    RowView,
};

impl<S: BindingSource> ShortcutsPage<S> {
    fn module_of<'a>(&'a self) -> impl Fn(usize) -> &'a str + 'a {
        move |i| self.source.action(i).module
    }

    /// The rows shown: a header for each module and its actions.
    pub fn count(&self) -> usize {
        row_count(self.source.len(), self.module_of())
    }

    /// The row the cursor is on (0 when there is none).
    pub fn cursor(&self) -> usize {
        self.cursor.selected()
    }

    /// What row `row` shows, or `None` past the last row.
    pub fn row(&self, row: usize) -> Option<RowView<'_>> {
        let shown = row_at(self.source.len(), self.module_of(), row)?;
        Some(match shown {
            Row::Header(module) => RowView::Header { module },
            Row::Action(i) => {
                let row = self.source.action(i);
                let stock = self.source.stock_action(&row.keys).is_some();
                RowView::Action {
                    row,
                    keys: KeyText::of(&row.keys),
                    marks: Marks::of(&row, stock),
                }
            }
        })
    }

    /// What the page asks besides the list.
    pub fn prompt(&self) -> Prompt<'_> {
        match self.mode {
            Mode::Browsing => Prompt::None,
            Mode::Capturing(id) => Prompt::Capturing {
                label: self.action_by_id(id).map_or("", |a| a.label),
            },
            Mode::Confirming { keys, .. } => Prompt::Confirm {
                what: self.source.stock_action(&keys).unwrap_or(""),
            },
        }
    }

    pub(super) fn row_of_action(&self, index: usize) -> Option<usize> {
        row_of(self.source.len(), self.module_of(), index)
    }

    /// The action under the cursor (`None` on a header or an empty list).
    pub(super) fn selected_action(&self) -> Option<ActionId> {
        match row_at(self.source.len(), self.module_of(), self.cursor.selected())? {
            Row::Action(i) => Some(self.source.action(i).id),
            Row::Header(_) => None,
        }
    }

    fn action_by_id(&self, id: ActionId) -> Option<ActionRow<'_>> {
        (0..self.source.len())
            .map(|i| self.source.action(i))
            .find(|a| a.id == id)
    }

    /// Whether the action under the cursor has keys of the user's.
    pub(super) fn selected_is_changed(&self) -> bool {
        self.selected_action()
            .and_then(|id| self.action_by_id(id))
            .is_some_and(|a| a.changed)
    }
}
