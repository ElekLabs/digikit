//! [`LeftPanel`]: the one owner of the browser's left panel pages: which page it shows (SORT and FILTER, the sort keys, the kinds) and what its rows say. The cursor on them is a `SidePanel`
//! component of the browser's focus.

use crate::{Category, ModuleList, SortKey};
use dkheader::category;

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

/// The rows a page shows and the row the cursor starts on: what the browser gives the panel's component (`SidePanel::show`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Show {
    pub(crate) count: usize,
    pub(crate) row: usize,
}

/// What a pick on a row of the panel does: change the page, choose something for the list, or both (a sort key is chosen and the panel goes back to its first page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pick {
    pub(crate) show: Option<Show>,
    pub(crate) choice: Option<Choice>,
}

/// Which page the left panel shows (SORT and FILTER, the sort keys, the kinds) and what its rows say. The cursor on the rows is the `SidePanel` component the browser's focus holds; the open and
/// close rules are that component's. The panel decides nothing about the list: a choice leaves it as a [`Choice`] for the browser to apply.
pub(crate) struct LeftPanel {
    page: Page,
}

impl LeftPanel {
    pub(crate) fn new() -> LeftPanel {
        LeftPanel { page: Page::Root }
    }

    /// Opens on the first page (the browser has opened the side).
    pub(crate) fn reset(&mut self, list: &ModuleList) -> Show {
        self.show(Page::Root, list)
    }

    /// NO on a page below the first goes back one page: the page shown, or `None` on the first page (NO leaves the panel).
    pub(crate) fn back(&mut self, list: &ModuleList) -> Option<Show> {
        (self.page != Page::Root).then(|| self.show(Page::Root, list))
    }

    /// Whether the rows show check marks (the sort keys and the kinds do; the first page does not).
    pub(crate) fn has_checks(&self) -> bool {
        self.page != Page::Root
    }

    /// The rows of the page shown.
    pub(crate) fn count(&self) -> usize {
        if self.page == Page::Root {
            ROOT_ROWS
        } else if self.page == Page::Sort {
            SortKey::ALL.len()
        } else {
            FILTER_ROWS
        }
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

    /// YES on `row` of the page shown.
    pub(crate) fn pick(&mut self, row: usize, list: &ModuleList) -> Pick {
        if self.page == Page::Root {
            let page = if row == 0 { Page::Sort } else { Page::Filter };
            Pick {
                show: Some(self.show(page, list)),
                choice: None,
            }
        } else if self.page == Page::Sort {
            Pick {
                show: Some(self.show(Page::Root, list)),
                choice: SortKey::ALL.get(row).map(|k| Choice::Sort(*k)),
            }
        } else if row == 0 {
            Pick {
                show: None,
                choice: Some(Choice::ClearFilter),
            }
        } else {
            Pick {
                show: None,
                choice: category::ROWS
                    .get(row - 1)
                    .and_then(|r| Category::of(r.1))
                    .map(Choice::Toggle),
            }
        }
    }

    /// Shows `page` with the cursor on the row in force (the sort key in use), or the first.
    fn show(&mut self, page: Page, list: &ModuleList) -> Show {
        self.page = page;
        let row = if page == Page::Sort {
            SortKey::ALL
                .iter()
                .position(|k| *k == list.sort())
                .unwrap_or(0)
        } else {
            0
        };
        Show {
            count: self.count(),
            row,
        }
    }
}

#[cfg(test)]
mod tests;
