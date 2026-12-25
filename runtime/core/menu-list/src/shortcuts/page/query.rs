//! What the screen reads from the page.

use super::{Level, Mode, ShortcutsPage, SCOPES};
use crate::shortcuts::{ActionId, ActionRow, BindingSource, KeyText, Marks, Note, RowView};

impl<S: BindingSource> ShortcutsPage<S> {
    pub fn level(&self) -> Level {
        self.level
    }

    /// The keys the page asks where to save, while it asks.
    pub fn choosing_keys(&self) -> Option<KeyText> {
        match self.mode {
            Mode::Choosing { chord, .. } => Some(KeyText::of(&chord.keys)),
            _ => None,
        }
    }

    /// The rows of the level: the modules, the actions of the open module, or the places to save to.
    pub fn count(&self) -> usize {
        if self.choosing_keys().is_some() {
            return self.scopes.count();
        }
        match self.level {
            Level::Modules => self.modules.count(),
            Level::Actions => self.actions.count(),
        }
    }

    /// The row the cursor is on in the level (0 when there is none).
    pub fn cursor(&self) -> usize {
        if self.choosing_keys().is_some() {
            return self.scopes.selected();
        }
        match self.level {
            Level::Modules => self.modules.selected(),
            Level::Actions => self.actions.selected(),
        }
    }

    /// The first row of the window the list shows.
    pub fn top(&self) -> usize {
        if self.choosing_keys().is_some() {
            return self.scopes.top();
        }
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
        if self.choosing_keys().is_some() {
            return SCOPES.get(row).map(|&(_, name)| RowView::Choice { name });
        }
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
        let row = self.source.action(index);
        row.clashed_by.is_some() || row.dropped
    }

    /// The line under the list: the prompt while capturing, or what was not done; else empty.
    pub fn note(&self) -> Note<'_> {
        // if-chains, not `match`: a match over the modes compiles to a jump table in the code section, which the ColdFire image check refuses
        if let Mode::Capturing(id) = self.mode {
            Note::Capturing {
                label: self.action_by_id(id).map_or("", |a| a.label),
            }
        } else if let Mode::NotSaved(why) = self.mode {
            Note::NotSaved(why)
        } else if matches!(self.mode, Mode::SaveProject) {
            Note::SaveProject
        } else if matches!(self.mode, Mode::Refused) {
            Note::NothingChanged
        } else {
            Note::None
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

    pub(super) fn action_by_id(&self, id: ActionId) -> Option<ActionRow<'_>> {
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
