//! [`Browser`]: the one owner of the state behind the MODULES browser view: the list model and the cursor on it.

use crate::{ModuleEntry, ModuleList};
use dkcontrols::{ControlEvent, ListAction, ListCursor, TurnCurve};

#[cfg(test)]
mod tests;

/// The rows the cursor pages by (FUNC with UP or DOWN): the tall block and the compact rows around it.
pub(crate) const ROWS_ON_SCREEN: usize = 5;
/// The stock list's item sensitivity (finding 202): LEFT and RIGHT adjust by it, which a list of modules does not use.
pub(crate) const SENSITIVITY: i32 = 16;

/// The list of modules and the stock list behaviour on it. The view draws from [`ModuleList`]'s queries and changes the browser only through these verbs; the cursor
/// is a dkcontrols [`ListCursor`] (the stock feel of keys, repeats and the level encoder), and it stays on the same module when the entries change.
pub struct Browser {
    list: ModuleList<'static>,
    cursor: ListCursor,
}

impl Browser {
    /// Writes an empty browser into `slot` (see [`ModuleList::init`]).
    ///
    /// # Safety
    /// `slot` is valid for writes and aligned.
    pub unsafe fn init(slot: *mut Browser) {
        ModuleList::init(core::ptr::addr_of_mut!((*slot).list));
        core::ptr::addr_of_mut!((*slot).cursor).write(ListCursor::new(
            0,
            ROWS_ON_SCREEN,
            SENSITIVITY,
            TurnCurve::stock_list(),
        ));
    }

    /// Replaces the entries; the cursor follows the module it was on.
    pub fn rebuild(&mut self, entries: &[ModuleEntry<'static>]) {
        self.rebuild_with(entries.len(), |i| entries[i]);
    }

    /// [`rebuild`](Self::rebuild) over `count` entries that `entry` makes one at a time.
    pub fn rebuild_with(&mut self, count: usize, entry: impl Fn(usize) -> ModuleEntry<'static>) {
        let row = self.list.rebuild_with(count, entry, self.cursor.selected());
        self.cursor.set_count(self.list.visible_count());
        self.cursor.select(row);
    }

    /// The number of rows shown.
    pub fn count(&self) -> usize {
        self.list.visible_count()
    }

    /// The row the cursor is on (0 when there is no row).
    pub fn cursor(&self) -> usize {
        self.cursor.selected()
    }

    /// One input event at the block clock reading `now`: what the list does with it (`Picked` is YES released on a row, `Back` NO released).
    pub fn input(&mut self, now: u32, event: &ControlEvent) -> ListAction {
        self.cursor.handle(now, event)
    }

    /// The index, in the entries given to [`rebuild`](Self::rebuild), of the module on `row`.
    pub fn entry_index(&self, row: usize) -> Option<usize> {
        self.list.entry_index(row)
    }
}
