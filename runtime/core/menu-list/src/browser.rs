//! [`Browser`]: the one owner of the state behind the MODULES browser view: the list model and the cursor on it.

use crate::{ModuleEntry, ModuleList};

#[cfg(test)]
mod tests;

/// The list of modules and the row the cursor is on. The view draws from [`ModuleList`]'s queries and changes the browser only through these verbs; the cursor stays on the same module when the entries or the sort change, and is clamped to the rows that are left.
pub struct Browser {
    list: ModuleList<'static>,
    cursor: usize,
}

impl Browser {
    /// Writes an empty browser into `slot` (see [`ModuleList::init`]).
    ///
    /// # Safety
    /// `slot` is valid for writes and aligned.
    pub unsafe fn init(slot: *mut Browser) {
        ModuleList::init(core::ptr::addr_of_mut!((*slot).list));
        core::ptr::addr_of_mut!((*slot).cursor).write(0);
    }

    /// Replaces the entries; the cursor follows the module it was on.
    pub fn rebuild(&mut self, entries: &[ModuleEntry<'static>]) {
        self.cursor = self.list.rebuild(entries, self.cursor);
    }

    /// [`rebuild`](Self::rebuild) over `count` entries that `entry` makes one at a time.
    pub fn rebuild_with(&mut self, count: usize, entry: impl Fn(usize) -> ModuleEntry<'static>) {
        self.cursor = self.list.rebuild_with(count, entry, self.cursor);
    }

    /// The number of rows shown.
    pub fn count(&self) -> usize {
        self.list.visible_count()
    }

    /// The row the cursor is on (0 when there is no row).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Moves the cursor by `rows` (negative: up), held to the first and the last row.
    pub fn step(&mut self, rows: i32) {
        let last = self.count().saturating_sub(1);
        let to = (self.cursor as i64 + rows as i64).clamp(0, last as i64);
        self.cursor = to as usize;
    }

    /// The index, in the entries given to [`rebuild`](Self::rebuild), of the module on `row`.
    pub fn entry_index(&self, row: usize) -> Option<usize> {
        self.list.entry_index(row)
    }
}
