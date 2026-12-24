//! [`Selection`]: the one owner of what the MODULES list has ticked, what is saved and what is loaded, one byte per module of the scan (in entry order). Every rule about a check mark and a pending change
//! is decided here; the menu reads the answers and makes the runtime calls.

use crate::{Mismatch, Pending, MAX_ENTRIES};

#[cfg(test)]
mod tests;

/// What leaving the list with NO does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Nothing to apply: close.
    Close,
    /// Ask `APPLY n CHANGES?`.
    Ask(u32),
    /// Safe mode: ask `APPLY & RESTART?` (with `n` changes, or 0 to leave safe mode).
    AskRestart(u32),
}

pub struct Selection {
    /// Read from a complete scan: only then may it replace the saved selection.
    complete: bool,
    count: usize,
    /// The pending selection: 1 for a ticked module.
    ticked: [u8; MAX_ENTRIES],
    saved: [u8; MAX_ENTRIES],
    /// 1 when the runtime has the module loaded, 2 while its DSP part still loads.
    loaded: [u8; MAX_ENTRIES],
}

impl Selection {
    pub const fn new() -> Selection {
        Selection {
            complete: false,
            count: 0,
            ticked: [0; MAX_ENTRIES],
            saved: [0; MAX_ENTRIES],
            loaded: [0; MAX_ENTRIES],
        }
    }

    /// The card or the saved selection could not be read: the list holds nothing, and nothing of it is saved.
    pub fn unread(&mut self) {
        self.load(0, |_| false, |_| 0);
        self.complete = false;
    }

    /// Whether the ticks may be written as the saved selection. False without a complete scan, whose ticks would drop modules that are saved.
    pub fn savable(&self) -> bool {
        self.complete
    }

    /// The state of a fresh scan: `count` modules (at most [`MAX_ENTRIES`]), `saved(i)` the saved selection, `loaded(i)` 0, 1 or 2 (loading). The ticks start as the saved ones.
    pub fn load(
        &mut self,
        count: usize,
        saved: impl Fn(usize) -> bool,
        loaded: impl Fn(usize) -> u8,
    ) {
        self.complete = true;
        self.count = count.min(MAX_ENTRIES);
        for i in 0..MAX_ENTRIES {
            let on = i < self.count;
            self.saved[i] = u8::from(on && saved(i));
            self.ticked[i] = self.saved[i];
            self.loaded[i] = if on { loaded(i) } else { 0 };
        }
    }

    fn is(&self, flags: &[u8; MAX_ENTRIES], i: usize) -> bool {
        i < self.count && flags[i] != 0
    }

    pub fn is_loaded(&self, i: usize) -> bool {
        self.is(&self.loaded, i)
    }

    /// Loaded in this boot, its DSP part not yet (the scan's `loaded` 2).
    pub fn is_loading(&self, i: usize) -> bool {
        i < self.count && self.loaded[i] == 2
    }

    /// Saved and ticked, but this boot did not load it (safe mode, or the load failed).
    fn not_loaded(&self, i: usize) -> bool {
        self.is(&self.ticked, i) && self.is(&self.saved, i) && !self.is_loaded(i)
    }

    /// The check mark of the row: ticked, but off for a saved module that is not loaded.
    pub fn checked(&self, i: usize) -> bool {
        self.is(&self.ticked, i) && !self.not_loaded(i)
    }

    /// Where the saved selection and the runtime disagree, with nothing pending.
    pub fn mismatch(&self, i: usize) -> Mismatch {
        if self.not_loaded(i) {
            Mismatch::NotLoaded
        } else if self.is_loaded(i) && !self.is(&self.saved, i) && !self.is(&self.ticked, i) {
            Mismatch::UnloadsAtRestart
        } else {
            Mismatch::None
        }
    }

    /// The change the user ticked and has not applied.
    pub fn pending(&self, i: usize) -> Pending {
        if self.mismatch(i) != Mismatch::None || self.is(&self.ticked, i) == self.is_loaded(i) {
            Pending::None
        } else if self.is_loaded(i) {
            Pending::Unload
        } else {
            Pending::Load
        }
    }

    /// Checks or unchecks module `i`. A module that is checked is unchecked (a saved one that is not loaded counts as unchecked for its mark, so YES unticks it). Ticking asks `fits` with the
    /// ticks as they would be; a `false` leaves the state as it was and returns `false`.
    pub fn toggle(&mut self, i: usize, fits: impl FnOnce(*const u8) -> bool) -> bool {
        if i >= self.count {
            return true;
        }
        if self.ticked[i] != 0 {
            self.ticked[i] = 0;
            return true;
        }
        self.ticked[i] = 1;
        if fits(self.ticked.as_ptr()) {
            return true;
        }
        self.ticked[i] = 0;
        false
    }

    /// The modules whose tick differs from the saved selection.
    pub fn changes(&self) -> u32 {
        (0..self.count)
            .filter(|&i| self.ticked[i] != self.saved[i])
            .count() as u32
    }

    pub fn leave(&self, safe: bool) -> Leave {
        let n = self.changes();
        if safe {
            Leave::AskRestart(n)
        } else if n == 0 {
            Leave::Close
        } else {
            Leave::Ask(n)
        }
    }

    /// Drops the pending changes.
    pub fn discard(&mut self) {
        self.ticked = self.saved;
    }

    /// The ticks are now the saved selection (the menu wrote them).
    pub fn saved(&mut self) {
        self.saved = self.ticked;
    }

    /// Ticked and saved modules, in entry order: what the menu writes as the selection.
    pub fn is_ticked(&self, i: usize) -> bool {
        self.is(&self.ticked, i)
    }

    /// The bytes of the ticks and of the loaded state, [`MAX_ENTRIES`] each, in entry order: the fit rule reads the ticks, and the host directory serves both to the tests.
    pub fn ticked_bytes(&self) -> *const u8 {
        self.ticked.as_ptr()
    }

    pub fn loaded_bytes(&self) -> *const u8 {
        self.loaded.as_ptr()
    }
}

impl Default for Selection {
    fn default() -> Self {
        Self::new()
    }
}
