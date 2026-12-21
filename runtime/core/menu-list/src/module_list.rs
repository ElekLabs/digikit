//! [`ModuleList`]: the entries, the filter, the sort and the visible rows of the MODULES list (the view model; navigation is `ListCursor`'s).

use crate::{Category, CategorySet, FilterLabel, ModuleEntry, Pending, SortKey};

#[cfg(test)]
mod tests;
mod view;

/// The most entries the list holds: the scan's (`SCAN_MAX` of abi.toml, `DKRT_SCAN_MAX` for C).
pub const MAX_ENTRIES: usize = dkrt_sdk::gen_abi::SCAN_MAX;

const BLANK: ModuleEntry<'static> = ModuleEntry::new("", "", Category::OTHER);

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
    /// Writes an empty list into `slot` field by field: the arrays are a few KiB, which a caller on a small stack cannot build and then move.
    ///
    /// # Safety
    /// `slot` is valid for writes and aligned; it holds a list afterwards (the old bytes are not dropped).
    pub unsafe fn init(slot: *mut Self) {
        use core::ptr::addr_of_mut;
        for i in 0..MAX_ENTRIES {
            addr_of_mut!((*slot).entries[i]).write(BLANK);
            addr_of_mut!((*slot).visible[i]).write(0);
        }
        addr_of_mut!((*slot).count).write(0);
        addr_of_mut!((*slot).filter).write(CategorySet::EMPTY);
        addr_of_mut!((*slot).sort).write(SortKey::Name);
        addr_of_mut!((*slot).visible_count).write(0);
    }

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
        self.rebuild_with(entries.len(), |i| entries[i], row)
    }

    /// [`rebuild`](Self::rebuild) over `count` entries that `entry` makes one at a time: a caller whose entries are another shape builds no array of its own.
    pub fn rebuild_with(
        &mut self,
        count: usize,
        entry: impl Fn(usize) -> ModuleEntry<'a>,
        row: usize,
    ) -> usize {
        self.change(row, |l| {
            l.count = count.min(MAX_ENTRIES);
            for i in 0..l.count {
                l.entries[i] = entry(i);
            }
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
            .filter(|&i| {
                let e = &self.entries[i];
                // a module hidden for its service is not one the filter hides
                e.pending != Pending::None && !(hidden_only && (in_view(i) || e.unmet))
            })
            .count()
    }
}

impl Default for ModuleList<'_> {
    fn default() -> Self {
        Self::new()
    }
}
