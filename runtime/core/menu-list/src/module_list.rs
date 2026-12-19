//! [`ModuleList`]: the entries, the filter, the sort and the visible rows of the MODULES list (the view model; navigation is `ListCursor`'s).

use crate::{Category, CategorySet, FilterLabel, ModuleEntry, Pending, SortKey};

#[cfg(test)]
mod tests;
mod view;

/// The most entries the list holds (the scan cap).
pub const MAX_ENTRIES: usize = 128;

const BLANK: ModuleEntry<'static> = ModuleEntry::new("", "", Category::Unknown);

/// The one owner of the list state. Entries are copied in by [`rebuild`](ModuleList::rebuild); the rest follows from the filter and the sort key. The list holds no cursor: each verb that changes the rows takes the row the caller's cursor is on and returns the row of the same module afterwards.
pub struct ModuleList<'a> {
    entries: [ModuleEntry<'a>; MAX_ENTRIES],
    count: usize,
    filter: CategorySet,
    sort: SortKey,
    /// Entry indices of the visible rows, in order.
    visible: [u8; MAX_ENTRIES],
    visible_count: usize,
}

impl<'a> ModuleList<'a> {
    pub fn new() -> Self {
        ModuleList {
            entries: [BLANK; MAX_ENTRIES],
            count: 0,
            filter: CategorySet::EMPTY,
            sort: SortKey::Name,
            visible: [0; MAX_ENTRIES],
            visible_count: 0,
        }
    }

    /// Replaces the entries (at most [`MAX_ENTRIES`]; the rest are dropped) and returns the new row of the module that was on `row`.
    pub fn rebuild(&mut self, entries: &[ModuleEntry<'a>], row: usize) -> usize {
        self.change(row, |l| {
            l.count = entries.len().min(MAX_ENTRIES);
            l.entries[..l.count].copy_from_slice(&entries[..l.count]);
        })
    }

    pub fn filter(&self) -> CategorySet {
        self.filter
    }

    pub fn sort(&self) -> SortKey {
        self.sort
    }

    /// Shows only `c`. These verbs take the row the cursor is on and return the module's new row.
    pub fn set_filter(&mut self, c: Category, row: usize) -> usize {
        self.change(row, |l| l.filter = CategorySet::only(c))
    }

    /// Adds `c` to the filter, or removes it when it is in.
    pub fn toggle_category(&mut self, c: Category, row: usize) -> usize {
        self.change(row, |l| l.filter = l.filter.toggled(c))
    }

    /// Shows all categories.
    pub fn clear_filter(&mut self, row: usize) -> usize {
        self.change(row, |l| l.filter = CategorySet::EMPTY)
    }

    pub fn set_sort(&mut self, key: SortKey, row: usize) -> usize {
        self.change(row, |l| l.sort = key)
    }

    /// The text of the filter bar: `ALL`, `FX`, `MACHINE+FX`.
    pub fn filter_label(&self) -> FilterLabel {
        self.filter.label()
    }

    /// Runs a change of entries, filter or sort and returns the row of the module that was on `row`
    /// (or the nearest valid row, 0 when nothing is visible).
    fn change(&mut self, row: usize, f: impl FnOnce(&mut Self)) -> usize {
        let id = self.visible(row).map(|e| e.id);
        f(self);
        self.build_visible();
        id.and_then(|id| self.index_of(id))
            .unwrap_or(row.min(self.visible_count.saturating_sub(1)))
    }

    fn pending_where(&self, hidden_only: bool) -> usize {
        let shown = self.visible_count;
        let in_view = |i: usize| self.visible[..shown].contains(&(i as u8));
        (0..self.count)
            .filter(|&i| self.entries[i].pending != Pending::None && !(hidden_only && in_view(i)))
            .count()
    }
}

impl Default for ModuleList<'_> {
    fn default() -> Self {
        Self::new()
    }
}
