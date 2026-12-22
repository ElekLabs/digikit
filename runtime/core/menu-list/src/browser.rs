//! [`Browser`]: the one owner of the state behind the MODULES browser view: the list model and the cursor on it.

use crate::panel::{Choice, LeftPanel, PanelInput};
use crate::{BrowserAction, ModuleEntry, ModuleList};
use dkcontrols::{ControlEvent, ListAction, ListCursor, TurnCurve};

#[cfg(test)]
mod tests;

/// The rows the cursor pages by (FUNC with UP or DOWN): the tall block and the compact rows around it.
pub(crate) const ROWS_ON_SCREEN: usize = 5;
/// The stock list's item sensitivity (finding 202): LEFT and RIGHT adjust by it, which a list of modules does not use.
pub(crate) const SENSITIVITY: i32 = 16;

/// The list of modules and the stock list behaviour on it. The view draws from the browser's queries and changes it only through these verbs; the cursor
/// is a dkcontrols [`ListCursor`] (the stock feel of keys, repeats and the level encoder), and it stays on the same module when the entries or the sort and filter change. The left panel
/// ([`LeftPanel`]) offers the sort and the filter; its choices are applied here, to the one list.
pub struct Browser {
    list: ModuleList<'static>,
    cursor: ListCursor,
    panel: LeftPanel,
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
        core::ptr::addr_of_mut!((*slot).panel).write(LeftPanel::new());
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

    /// One input event at the block clock reading `now`: the panel's when it is open (or the key that opens it), else the list's (`Picked` is YES released on a row, `Back` NO released).
    pub fn input(&mut self, now: u32, event: &ControlEvent) -> BrowserAction {
        let step = self.panel.input(now, event, &self.list);
        if step == PanelInput::Pass {
            return self.list_input(now, event);
        }
        if let PanelInput::Choose(choice) = step {
            self.apply(choice);
            BrowserAction::Changed
        } else if step == PanelInput::Close {
            BrowserAction::Back
        } else if step == PanelInput::Unhandled {
            BrowserAction::Unhandled
        } else {
            BrowserAction::Consumed
        }
    }

    // compares, not a `match`: a match over the variants compiles to a jump table in the code section, which the ColdFire image check refuses
    fn list_input(&mut self, now: u32, event: &ControlEvent) -> BrowserAction {
        let action = self.cursor.handle(now, event);
        if action == ListAction::Unhandled {
            BrowserAction::Unhandled
        } else if action == ListAction::Moved {
            BrowserAction::Moved
        } else if action == ListAction::Back {
            BrowserAction::Back
        } else if let ListAction::Picked(row) = action {
            BrowserAction::Picked(row)
        } else {
            // consumed, or LEFT and RIGHT that would adjust an item: a module has no value
            BrowserAction::Consumed
        }
    }

    fn apply(&mut self, choice: Choice) {
        let row = self.cursor.selected();
        let row = if let Choice::Sort(key) = choice {
            self.list.set_sort(key, row)
        } else if let Choice::Toggle(c) = choice {
            self.list.toggle_category(c, row)
        } else {
            self.list.clear_filter(row)
        };
        self.cursor.set_count(self.list.visible_count());
        self.cursor.select(row);
    }

    /// Whether the left panel is open.
    pub fn panel_open(&self) -> bool {
        self.panel.is_open()
    }

    /// Whether the panel's rows have check marks.
    pub fn panel_checks(&self) -> bool {
        self.panel.has_checks()
    }

    pub fn panel_count(&self) -> usize {
        self.panel.count()
    }

    pub fn panel_selected(&self) -> usize {
        self.panel.selected()
    }

    /// The first panel row in the window.
    pub fn panel_top(&self) -> usize {
        self.panel.top()
    }

    /// The text of panel row `i` into `out`; returns its length.
    pub fn panel_item(&self, i: usize, out: &mut [u8]) -> usize {
        self.panel.item(&self.list, i, out)
    }

    pub fn panel_checked(&self, i: usize) -> bool {
        self.panel.checked(&self.list, i)
    }

    /// The filter bar's text into `out` (0 bytes when no filter is on and the bar is not shown).
    pub fn bar_text(&self, out: &mut [u8]) -> usize {
        self.list.filter_bar(out)
    }

    /// Whether the filter leaves no row on a card that has modules.
    pub fn is_empty_result(&self) -> bool {
        self.list.is_empty_result()
    }

    /// The index, in the entries given to [`rebuild`](Self::rebuild), of the module on `row`.
    pub fn entry_index(&self, row: usize) -> Option<usize> {
        self.list.entry_index(row)
    }
}
