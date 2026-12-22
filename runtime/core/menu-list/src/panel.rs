//! [`LeftPanel`]: the one owner of the browser's left side panel: which page it shows (SORT and FILTER, the sort keys, the kinds) and its cursor. The open and close rules are dkcontrols' [`SidePanel`], which the
//! [`Browser`](crate::Browser) holds for both panels, the rows are the panel's [`ListCursor`]; the panel decides nothing about the list: a choice leaves it as a [`Choice`] for the browser to apply.

use crate::{Category, ModuleList, SortKey};
use dkcontrols::{
    Control, ControlEvent, ListAction, ListCursor, PanelAction, SidePanel, TurnCurve,
};
use dkheader::category;

/// The rows a side panel draws (the stock pitch over the screen).
pub(crate) const ROWS_ON_SCREEN: usize = 8;
pub(crate) const SENSITIVITY: i32 = 16;
/// The page rows: `SORT <key>` and `FILTER`.
const ROOT_ROWS: usize = 2;
/// The filter page: `<CLEAR>`, then one row per category.
const FILTER_ROWS: usize = 1 + category::ROWS.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Root,
    Sort,
    Filter,
}

/// What a row of the panel asks the list to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Sort(SortKey),
    Toggle(Category),
    ClearFilter,
}

/// What the panel did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PanelInput {
    /// Taken, nothing for the list.
    Consumed,
    /// The panel is open and the key is not its: it goes on to the stack below.
    Unhandled,
    /// A row chose this.
    Choose(Choice),
}

pub(crate) struct LeftPanel {
    page: Page,
    cursor: ListCursor,
}

impl LeftPanel {
    pub(crate) fn new() -> LeftPanel {
        LeftPanel {
            page: Page::Root,
            cursor: ListCursor::new(
                ROOT_ROWS,
                ROWS_ON_SCREEN,
                SENSITIVITY,
                TurnCurve::stock_list(),
            ),
        }
    }

    /// Opens on the first page (the browser has opened the side).
    pub(crate) fn reset(&mut self, list: &ModuleList) {
        self.show(Page::Root, list);
    }

    /// Whether the rows show check marks (the sort keys and the kinds do; the first page does not).
    pub(crate) fn has_checks(&self) -> bool {
        self.page != Page::Root
    }

    pub(crate) fn count(&self) -> usize {
        self.cursor.count()
    }

    pub(crate) fn selected(&self) -> usize {
        self.cursor.selected()
    }

    pub(crate) fn top(&self) -> usize {
        self.cursor.top()
    }

    /// The text of row `i` into `out`, cut to its length; returns the bytes written.
    pub(crate) fn item(&self, list: &ModuleList, i: usize, out: &mut [u8]) -> usize {
        if i >= self.count() {
            return 0;
        }
        let mut n = 0;
        let mut put = |s: &str| {
            for b in s.bytes() {
                if n < out.len() {
                    out[n] = b;
                    n += 1;
                }
            }
        };
        if self.page == Page::Root {
            if i == 0 {
                put("SORT ");
                put(list.sort().word());
            } else {
                put("FILTER");
            }
        } else if self.page == Page::Sort {
            put(SortKey::ALL[i].word());
        } else if i == 0 {
            put("<CLEAR>");
        } else {
            put(category::ROWS[i - 1].2);
        }
        n
    }

    /// Whether row `i` is ticked: the sort key in force, or a kind in the filter.
    pub(crate) fn checked(&self, list: &ModuleList, i: usize) -> bool {
        if i >= self.count() {
            false
        } else if self.page == Page::Sort {
            SortKey::ALL[i] == list.sort()
        } else if self.page == Page::Filter && i > 0 {
            Category::of(category::ROWS[i - 1].1).is_some_and(|c| list.filter().contains(c))
        } else {
            false
        }
    }

    /// One event at the block clock reading `now` while the left panel is open (`side` is the browser's), over the list the panel narrows.
    pub(crate) fn input(
        &mut self,
        side: &mut SidePanel,
        now: u32,
        event: &ControlEvent,
        list: &ModuleList,
    ) -> PanelInput {
        // NO on a page below the first goes back one page; on the first page it leaves the panel
        if event.control() == Control::No && event.tap() && self.page != Page::Root {
            self.show(Page::Root, list);
            return PanelInput::Consumed;
        }
        if side.handle(event) != PanelAction::Unhandled {
            return PanelInput::Consumed;
        }
        let action = self.cursor.handle(now, event);
        if action == ListAction::Unhandled {
            PanelInput::Unhandled
        } else if let ListAction::Picked(row) = action {
            self.pick(row, list)
        } else {
            PanelInput::Consumed
        }
    }

    fn pick(&mut self, row: usize, list: &ModuleList) -> PanelInput {
        if self.page == Page::Root {
            self.show(if row == 0 { Page::Sort } else { Page::Filter }, list);
            PanelInput::Consumed
        } else if self.page == Page::Sort {
            self.show(Page::Root, list);
            PanelInput::Choose(Choice::Sort(SortKey::ALL[row]))
        } else if row == 0 {
            PanelInput::Choose(Choice::ClearFilter)
        } else {
            match Category::of(category::ROWS[row - 1].1) {
                Some(c) => PanelInput::Choose(Choice::Toggle(c)),
                None => PanelInput::Consumed,
            }
        }
    }

    /// Shows `page` with the cursor on the row in force (the sort key in use), or the first.
    fn show(&mut self, page: Page, list: &ModuleList) {
        self.page = page;
        let (count, row) = if page == Page::Root {
            (ROOT_ROWS, 0)
        } else if page == Page::Sort {
            let at = SortKey::ALL.iter().position(|k| *k == list.sort());
            (SortKey::ALL.len(), at.unwrap_or(0))
        } else {
            (FILTER_ROWS, 0)
        };
        self.cursor.set_count(count);
        self.cursor.select(row);
    }
}

#[cfg(test)]
mod tests;
