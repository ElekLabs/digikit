//! [`PageSlot`]: the one page that is open and the number of its opening. An answer that comes late (a confirm) names the opening it was asked in, so for a page that is gone it does nothing.

use super::{capi, BindingSource, ShortcutsPage};

#[cfg(test)]
mod tests;

/// The open page, if any. The owner of the pages' lifecycle keeps one and tells it of each open and close.
pub struct PageSlot<S: BindingSource> {
    page: *mut ShortcutsPage<S>,
    /// Counts the openings.
    opening: u32,
}

impl<S: BindingSource> PageSlot<S> {
    pub const fn new() -> PageSlot<S> {
        PageSlot {
            page: core::ptr::null_mut(),
            opening: 0,
        }
    }

    /// `page` is the open page now.
    ///
    /// # Safety
    /// `page` stays valid until [`close`](Self::close) is called for it, and nothing else uses it during a call on the slot.
    pub unsafe fn open(&mut self, page: *mut ShortcutsPage<S>) {
        self.page = page;
        self.opening = self.opening.wrapping_add(1);
    }

    /// `page` is about to end: it gets no answer any more. Nothing for a page that is not the open one.
    pub fn close(&mut self, page: *const ShortcutsPage<S>) {
        if core::ptr::eq(self.page, page) {
            self.page = core::ptr::null_mut();
        }
    }

    /// The number a question asked now is answered with.
    pub fn opening(&self) -> u32 {
        self.opening
    }

    /// The answer to the confirm asked in `opening`: it reaches the page only while that opening is the open one. Returns whether a page changed.
    pub fn answer(&mut self, opening: u32, how: u32) -> bool {
        if opening != self.opening || self.page.is_null() {
            return false;
        }
        // SAFETY: `open`'s contract: the page is valid until it is closed
        unsafe { capi::answer(&mut *self.page, how) }
    }
}

impl<S: BindingSource> Default for PageSlot<S> {
    fn default() -> PageSlot<S> {
        PageSlot::new()
    }
}
