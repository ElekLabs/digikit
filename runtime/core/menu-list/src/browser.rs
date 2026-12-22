//! [`Browser`]: the one owner of the state behind the MODULES browser view: the list model and the cursor on it.

use crate::actions::{Action, ActionsPanel, Step};
use crate::info::InfoFacts;
use crate::info_page::{InfoPage, InfoStep};
use crate::panel::{Choice, LeftPanel, PanelInput};
use crate::{BrowserAction, ModuleEntry, ModuleList};
use dkcontrols::{
    ControlEvent, ListAction, ListCursor, PanelAction, PanelSide, SidePanel, TurnCurve,
};

#[cfg(test)]
mod tests;

/// The rows the cursor pages by (FUNC with UP or DOWN): the tall block and the compact rows around it.
const ROWS_ON_SCREEN: usize = 5;
/// The stock list's item sensitivity (finding 202): LEFT and RIGHT adjust by it, which a list of modules does not use.
const SENSITIVITY: i32 = 16;

/// The list of modules and the stock list behaviour on it. The view draws from the browser's queries and changes it only through these verbs; the cursor
/// is a dkcontrols [`ListCursor`] (the stock feel of keys, repeats and the level encoder), and it stays on the same module when the entries or the sort and filter change. The left panel
/// ([`LeftPanel`]) offers the sort and the filter; its choices are applied here, to the one list. The right panel ([`ActionsPanel`]) offers LOAD or UNLOAD and INFO for the module under the cursor; the INFO
/// page ([`InfoPage`]) takes the keys while it is open. One [`SidePanel`] decides which side is open.
pub struct Browser {
    list: ModuleList<'static>,
    cursor: ListCursor,
    side: SidePanel,
    panel: LeftPanel,
    actions: ActionsPanel,
    info: InfoPage,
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
        core::ptr::addr_of_mut!((*slot).side).write(SidePanel::new(true, true));
        core::ptr::addr_of_mut!((*slot).panel).write(LeftPanel::new());
        core::ptr::addr_of_mut!((*slot).actions).write(ActionsPanel::new());
        core::ptr::addr_of_mut!((*slot).info).write(InfoPage::new());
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

    /// One input event at the block clock reading `now`: the INFO page's when it is open, else a panel's when one is open (or the key that opens one), else the list's (`Picked` is YES released on a row, `Back` NO released).
    pub fn input(&mut self, now: u32, event: &ControlEvent) -> BrowserAction {
        if self.info.is_open() {
            return self.info_input(now, event);
        }
        let open = self.side.open();
        if open == Some(PanelSide::Left) {
            self.left_input(now, event)
        } else if open == Some(PanelSide::Right) {
            self.right_input(now, event)
        } else {
            self.main_input(now, event)
        }
    }

    // compares, not a `match`: see `list_input`
    fn main_input(&mut self, now: u32, event: &ControlEvent) -> BrowserAction {
        let action = self.side.handle(event);
        if action == PanelAction::Open(PanelSide::Left) {
            self.panel.reset(&self.list);
            BrowserAction::Consumed
        } else if action == PanelAction::Open(PanelSide::Right) {
            self.open_actions();
            BrowserAction::Consumed
        } else if action == PanelAction::Close {
            BrowserAction::Back
        } else if action == PanelAction::Ignored {
            BrowserAction::Consumed
        } else {
            self.list_input(now, event)
        }
    }

    /// RIGHT: the actions of the module under the cursor. A list with no row has none, so the panel does not open.
    fn open_actions(&mut self) {
        match self.list.visible(self.cursor.selected()) {
            Some(e) => self.actions.show(e.ticked()),
            None => self.side = SidePanel::new(true, true),
        }
    }

    fn left_input(&mut self, now: u32, event: &ControlEvent) -> BrowserAction {
        let step = self.panel.input(&mut self.side, now, event, &self.list);
        if let PanelInput::Choose(choice) = step {
            self.apply(choice);
            BrowserAction::Changed
        } else if step == PanelInput::Unhandled {
            BrowserAction::Unhandled
        } else {
            BrowserAction::Consumed
        }
    }

    fn right_input(&mut self, now: u32, event: &ControlEvent) -> BrowserAction {
        if self.side.handle(event) != PanelAction::Unhandled {
            return BrowserAction::Consumed;
        }
        let step = self.actions.input(now, event);
        if step == Step::Unhandled {
            return BrowserAction::Unhandled;
        }
        let Step::Do(action) = step else {
            return BrowserAction::Consumed;
        };
        // a chosen action leaves the panel, as a stock action does
        self.side = SidePanel::new(true, true);
        let row = self.cursor.selected();
        if action == Action::Toggle {
            BrowserAction::Picked(row)
        } else {
            BrowserAction::InfoWanted(row)
        }
    }

    fn info_input(&mut self, now: u32, event: &ControlEvent) -> BrowserAction {
        if self.info.input(now, event) == InfoStep::Unhandled {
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

    /// The side of the open panel, if one is.
    pub fn panel_side(&self) -> Option<PanelSide> {
        self.side.open()
    }

    /// Whether a side panel is open.
    pub fn panel_open(&self) -> bool {
        self.side.open().is_some()
    }

    fn left_open(&self) -> bool {
        self.side.open() == Some(PanelSide::Left)
    }

    /// Whether the open panel's rows have check marks (the right panel's never do).
    pub fn panel_checks(&self) -> bool {
        self.left_open() && self.panel.has_checks()
    }

    pub fn panel_count(&self) -> usize {
        if self.left_open() {
            self.panel.count()
        } else if self.panel_open() {
            self.actions.count()
        } else {
            0
        }
    }

    pub fn panel_selected(&self) -> usize {
        if self.left_open() {
            self.panel.selected()
        } else {
            self.actions.selected()
        }
    }

    /// The first panel row in the window.
    pub fn panel_top(&self) -> usize {
        if self.left_open() {
            self.panel.top()
        } else {
            0
        }
    }

    /// The text of panel row `i` into `out`; returns its length.
    pub fn panel_item(&self, i: usize, out: &mut [u8]) -> usize {
        if self.left_open() {
            return self.panel.item(&self.list, i, out);
        }
        let word = self.actions.word(i).as_bytes();
        let n = word.len().min(out.len());
        out[..n].copy_from_slice(&word[..n]);
        n
    }

    pub fn panel_checked(&self, i: usize) -> bool {
        self.left_open() && self.panel.checked(&self.list, i)
    }

    /// Opens the INFO page of `entry` over the list from `facts` (the view gathers them after [`BrowserAction::InfoWanted`]). Nothing else changes: the list, the cursor and the panels stay as they were.
    pub fn open_info(&mut self, entry: &ModuleEntry, facts: &InfoFacts) {
        self.info.open(entry, facts);
    }

    pub fn info_open(&self) -> bool {
        self.info.is_open()
    }

    pub fn info_count(&self) -> usize {
        self.info.count()
    }

    /// The first row of the page in the window.
    pub fn info_top(&self) -> usize {
        self.info.top()
    }

    /// The screen holds `fit` rows of the INFO page: the view says so on every draw, from its layout.
    pub fn set_info_fit(&mut self, fit: usize) {
        self.info.set_fit(fit);
    }

    /// The label and the value of INFO row `i`, each into its buffer; returns the lengths, or none past the last row.
    pub fn info_row(&self, i: usize, label: &mut [u8], value: &mut [u8]) -> Option<(usize, usize)> {
        let row = self.info.row(i)?;
        let copy = |from: &str, to: &mut [u8]| {
            let n = from.len().min(to.len());
            to[..n].copy_from_slice(&from.as_bytes()[..n]);
            n
        };
        Some((copy(row.label, label), copy(row.value(), value)))
    }

    /// The module on `row` (the cursor's, for the view that opens its INFO).
    pub fn entry(&self, row: usize) -> Option<&ModuleEntry<'static>> {
        self.list.visible(row)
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
