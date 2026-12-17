use crate::PeekAction;

/// What a [`CellPage`](crate::CellPage) did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellAction {
    /// The turn gives cell `cell` (counted over all pages) the new `value`; the caller writes it, and may refuse.
    Changed { cell: usize, value: i32 },
    /// LEFT or RIGHT moved to another page of cells (the new page is `CellPage::page`).
    PageChanged,
    /// The parameter page key of this page (only with `CellPage::with_page_keys`).
    PageKey(PeekAction),
    /// Taken, nothing changed: a turn that emits nothing, an encoder without a cell, an end of the pages.
    Consumed,
    /// Not the page's: YES, NO, PAGE and every other key go on.
    Unhandled,
}
