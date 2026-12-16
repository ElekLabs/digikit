//! The pages of a machine's source view after its first, for a view that keeps one page count for every track: the count is set live from the machine type of the current
//! track. `SourcePages` is the module-facing answer over the table of native pages: how many pages the type shows (the stock page, then each native page after the first) and
//! the parameter code of a knob on each of them. The view is reached through [`PageCursor`], so every rule has a host test over a fake.
//!
//! A device whose page rows give the machine its own page count (its type tables) has no use for it: the table's own lookups (`PageTable::lookup`, `PageTable::code`) serve it.
//! Both flows read the same table by the same rule, so one module declaration gives the same pages and codes on every device (`tests.rs`).
use crate::native_page::{PageTable, PAGES};

/// The page vector and current page of a view that serves every track.
pub trait PageCursor {
    /// The current page index.
    fn index(&self) -> u32;
    fn set_index(&self, index: u32);
    /// The number of pages the view shows now.
    fn count(&self) -> u32;
    fn set_count(&self, count: u32);
}

/// The pages of the source view over the table of native pages.
pub struct SourcePages<'a> {
    table: &'a PageTable,
}
impl<'a> SourcePages<'a> {
    /// The most pages the view can show: the stock page and one for each native page after the first. It is the capacity the view's page vector is built with.
    pub const CAPACITY: u32 = PAGES;
    /// The code the firmware's multi-track edit takes as "no parameter for this track": it skips the track (finding 208).
    pub const SKIP: i32 = 0;

    pub fn new(table: &'a PageTable) -> Self {
        SourcePages { table }
    }

    /// The number of pages machine type `ty` shows: 1 (the stock page) plus a page for each native page after the first the type has; a negative type has one.
    pub fn count(&self, ty: i32) -> u32 {
        1 + (1..PAGES)
            .filter(|&page| self.table.lookup(page, ty).is_some())
            .count() as u32
    }

    /// Makes the view show the pages of `ty`: sets the count and keeps the current page inside it.
    pub fn sync(&self, ty: i32, view: &impl PageCursor) {
        let count = self.count(ty);
        if view.count() != count {
            view.set_count(count);
        }
        if view.index() >= count {
            view.set_index(count - 1);
        }
    }

    /// The parameter code of knob `knob` on page `page` of type `ty`: `None` where the type has no such page (the firmware's own code: a stock type's first page, or a module without an overlay page 0). Page 0 of a module is its stock-overlay page, so its bindings decide
    /// the knobs of the stock page, as they do through the table on a device with page rows (an overlay page). A knob the page does
    /// not bind answers `Some(0)`, as the table's own mapping does.
    pub fn code(&self, ty: i32, page: u32, knob: u32) -> Option<i32> {
        self.table
            .lookup(page, ty)
            .map(|p| p.encoder_code(knob))
            .filter(|&code| code >= 0)
    }

    /// The code of knob `knob` on page `page` for one more selected track of type `ty` in a multi-track edit: that page's code, or [`SourcePages::SKIP`] for a track whose type
    /// has no such page, so the edit skips the track and never writes another page's parameter.
    pub fn multi_code(&self, ty: i32, page: u32, knob: u32) -> i32 {
        self.code(ty, page, knob).unwrap_or(Self::SKIP)
    }
}

#[cfg(test)]
mod tests;
