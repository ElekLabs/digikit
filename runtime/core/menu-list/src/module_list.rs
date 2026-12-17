//! [`ModuleList`]: the entries, the filter, the sort and the cursor of the MODULES list.

use crate::{Category, CategorySet, FilterLabel, ModuleEntry, Pending, SortKey};

mod cursor;
#[cfg(test)]
mod tests;
mod view;

/// The most entries the list holds (the scan cap).
pub const MAX_ENTRIES: usize = 128;

const BLANK: ModuleEntry<'static> = ModuleEntry::new("", Category::Unknown);

/// The one owner of the list state. Entries are copied in by [`rebuild`](ModuleList::rebuild); the rest follows from the filter, the sort key and the cursor.
pub struct ModuleList<'a> {
    entries: [ModuleEntry<'a>; MAX_ENTRIES],
    count: usize,
    filter: CategorySet,
    sort: SortKey,
    /// Entry indices of the visible rows, in order.
    visible: [u8; MAX_ENTRIES],
    visible_count: usize,
    /// A row of the visible list; 0 when it is empty.
    cursor: usize,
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
            cursor: 0,
        }
    }

    /// Replaces the entries (at most [`MAX_ENTRIES`]; the rest are dropped) and keeps the cursor on the module of the same name if it is still visible.
    pub fn rebuild(&mut self, entries: &[ModuleEntry<'a>]) {
        let name = self.cursor_entry().map(|e| e.name);
        self.count = entries.len().min(MAX_ENTRIES);
        self.entries[..self.count].copy_from_slice(&entries[..self.count]);
        self.refresh(name);
    }

    pub fn filter(&self) -> CategorySet {
        self.filter
    }

    pub fn sort(&self) -> SortKey {
        self.sort
    }

    /// Shows only `c`.
    pub fn set_filter(&mut self, c: Category) {
        self.change(|l| l.filter = CategorySet::only(c));
    }

    /// Adds `c` to the filter, or removes it when it is in.
    pub fn toggle_category(&mut self, c: Category) {
        self.change(|l| l.filter = l.filter.toggled(c));
    }

    /// Shows all categories.
    pub fn clear_filter(&mut self) {
        self.change(|l| l.filter = CategorySet::EMPTY);
    }

    pub fn set_sort(&mut self, key: SortKey) {
        self.change(|l| l.sort = key);
    }

    /// The text of the filter bar: `ALL`, `FX`, `MACHINE+FX`.
    pub fn filter_label(&self) -> FilterLabel {
        self.filter.label()
    }

    /// Runs a change of filter or sort and keeps the cursor on its module.
    fn change(&mut self, f: impl FnOnce(&mut Self)) {
        let name = self.cursor_entry().map(|e| e.name);
        f(self);
        self.refresh(name);
    }

    /// Rebuilds the visible map and puts the cursor on `keep` if it is visible, else clamps it.
    fn refresh(&mut self, keep: Option<&str>) {
        self.build_visible();
        let found =
            keep.and_then(|n| (0..self.visible_count).find(|&i| self.entry_at(i).name == n));
        self.cursor = found.unwrap_or(self.cursor.min(self.visible_count.saturating_sub(1)));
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
