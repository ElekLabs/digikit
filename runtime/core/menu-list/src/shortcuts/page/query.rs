//! What the screen reads from the page.

use super::{Level, Mode, ShortcutsPage};
use crate::shortcuts::{ActionId, ActionRow, BindingSource, KeyText, Mark, Marks, Note, RowView};

impl<S: BindingSource> ShortcutsPage<S> {
    pub fn level(&self) -> Level {
        self.level
    }

    /// The rows of the level: the modules, or the actions of the open module.
    pub fn count(&self) -> usize {
        match self.level {
            Level::Modules => self.modules.count(),
            Level::Actions => self.actions.count(),
        }
    }

    /// The row the cursor is on in the level (0 when there is none).
    pub fn cursor(&self) -> usize {
        match self.level {
            Level::Modules => self.modules.selected(),
            Level::Actions => self.actions.selected(),
        }
    }

    /// The first row of the window the list shows.
    pub fn top(&self) -> usize {
        match self.level {
            Level::Modules => self.modules.top(),
            Level::Actions => self.actions.top(),
        }
    }

    /// The open module's name on the second level.
    pub fn open_module_name(&self) -> Option<&str> {
        if self.level != Level::Actions {
            return None;
        }
        let first = self.span(self.modules.selected())?.start;
        Some(self.source.action(first).module)
    }

    /// What row `row` of the level shows, or `None` past the last row.
    pub fn row(&self, row: usize) -> Option<RowView<'_>> {
        match self.level {
            Level::Modules => {
                let span = self.span(row)?;
                Some(RowView::Module {
                    name: self.source.action(span.start).module,
                    actions: span.len(),
                    clash: span.into_iter().any(|i| self.clashes(i)),
                })
            }
            Level::Actions => {
                let span = self.span(self.modules.selected())?;
                let index = span.start.checked_add(row).filter(|i| *i < span.end)?;
                let row = self.source.action(index);
                let stock = self.source.stock_action(&row.keys).is_some();
                Some(RowView::Action {
                    row,
                    keys: KeyText::of(&row.keys),
                    marks: Marks::of(&row, stock),
                })
            }
        }
    }

    fn clashes(&self, index: usize) -> bool {
        self.source.action(index).clashed_by.is_some()
    }

    /// The line under the list: about the row under the cursor, or what the page waits for.
    pub fn note(&self) -> Note<'_> {
        match self.mode {
            Mode::Capturing(id) => Note::Capturing {
                label: self.action_by_id(id).map_or("", |a| a.label),
            },
            Mode::Confirming { .. } => Note::None,
            Mode::Browsing => match self.row(self.cursor()) {
                Some(RowView::Action { row, marks, .. }) => match marks.first() {
                    Some(Mark::Clash) => Note::ClashWith {
                        module: row.clashed_by.unwrap_or(""),
                        more: row.clashed_by_more,
                    },
                    Some(Mark::Stock) => {
                        Note::Stock(self.source.stock_action(&row.keys).unwrap_or(""))
                    }
                    Some(Mark::PageOnly) => Note::PageOnly,
                    Some(Mark::Changed) => Note::Changed,
                    None => Note::None,
                },
                _ => Note::None,
            },
        }
    }

    /// The action under the cursor (`None` on the first level or an empty list).
    pub(super) fn selected_action(&self) -> Option<ActionId> {
        if self.level != Level::Actions {
            return None;
        }
        let span = self.span(self.modules.selected())?;
        let index = span.start + self.actions.selected();
        (index < span.end).then(|| self.source.action(index).id)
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
