//! Moving the cursor.

use super::ModuleList;
use crate::ModuleEntry;

impl<'a> ModuleList<'a> {
    /// The visible row the cursor is on.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn cursor_entry(&self) -> Option<&ModuleEntry<'a>> {
        self.visible(self.cursor)
    }

    /// Moves by `n` rows (negative is up), stopping at the ends.
    pub fn move_cursor(&mut self, n: isize) {
        let last = self.visible_count.saturating_sub(1) as isize;
        self.cursor = (self.cursor as isize).saturating_add(n).clamp(0, last) as usize;
    }

    /// Moves a page of `rows` rows down (`dir` > 0) or up (`dir` < 0).
    pub fn page(&mut self, dir: isize, rows: usize) {
        self.move_cursor(dir.signum() * rows as isize);
    }
}
