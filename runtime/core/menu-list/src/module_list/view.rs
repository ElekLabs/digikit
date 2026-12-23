//! What the menu reads from the list.

use super::ModuleList;
use crate::ModuleEntry;

impl<'a> ModuleList<'a> {
    pub(super) fn build_visible(&mut self) {
        let mut n = 0;
        for i in 0..self.count {
            if !self.entries[i].unmet
                && (self.filter.is_empty() || self.filter.contains(self.entries[i].category))
            {
                self.visible[n] = i as u8;
                n += 1;
            }
        }
        self.visible_count = n;
        // Stable insertion sort: n is at most MAX_ENTRIES and ties keep the input order.
        for k in 1..n {
            let mut j = k;
            while j > 0
                && self
                    .sort
                    .compare(self.entry_at(j), self.entry_at(j - 1))
                    .is_lt()
            {
                self.visible.swap(j, j - 1);
                j -= 1;
            }
        }
    }

    pub(super) fn entry_at(&self, row: usize) -> &ModuleEntry<'a> {
        &self.entries[self.visible[row] as usize]
    }

    /// The number of visible rows.
    pub fn visible_count(&self) -> usize {
        self.visible_count
    }

    /// The entry at visible row `i`.
    pub fn visible(&self, i: usize) -> Option<&ModuleEntry<'a>> {
        (i < self.visible_count).then(|| self.entry_at(i))
    }

    /// The index, in the entries last given to `rebuild`, of the module on visible row `i`.
    pub fn entry_index(&self, i: usize) -> Option<usize> {
        (i < self.visible_count).then(|| self.visible[i] as usize)
    }

    /// The visible row of the module with `id`.
    pub fn index_of(&self, id: &str) -> Option<usize> {
        (0..self.visible_count).find(|&i| self.entry_at(i).id == id)
    }

    /// Whether the filter matches nothing while the card has modules: the "NO MODULES OF THIS TYPE" case.
    pub fn is_empty_result(&self) -> bool {
        self.visible_count == 0 && self.entries[..self.count].iter().any(|e| !e.unmet)
    }

    /// All pending changes, visible or not (APPLY counts them).
    pub fn pending_count(&self) -> usize {
        self.pending_where(false)
    }

    /// Pending changes the filter hides (the "+n HIDDEN" of the filter bar).
    pub fn hidden_pending_count(&self) -> usize {
        self.pending_where(true)
    }
}

impl<'a> ModuleList<'a> {
    /// The text of the filter bar into `out` (cut to its length): the kinds in the filter, then `+n HIDDEN` when the filter hides pending changes. Returns the bytes written; 0 when no filter is on
    /// (the bar is not shown).
    pub fn filter_bar(&self, out: &mut [u8]) -> usize {
        if self.filter.is_empty() {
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
        put(self.filter.label().as_str());
        let hidden = self.hidden_pending_count();
        if hidden > 0 {
            put(" +");
            let mut digits = [0u8; 3];
            let mut k = 0;
            let mut v = hidden.min(999);
            while v > 0 {
                digits[k] = b'0' + (v % 10) as u8;
                v /= 10;
                k += 1;
            }
            while k > 0 {
                k -= 1;
                put(core::str::from_utf8(&digits[k..k + 1]).unwrap_or(""));
            }
            put(" HIDDEN");
        }
        n
    }
}
