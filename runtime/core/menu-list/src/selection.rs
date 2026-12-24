//! [`Selection`]: the one owner of what the MODULES list has ticked, what is saved and what is loaded, one byte per module of the scan (in entry order). Every rule about a check mark and a pending change
//! is decided here; the menu reads the answers and makes the runtime calls.
//!
//! The saved selection is the store's path list, not these bytes: a scan may not show all of it (more files than it holds, a path too long for a row), so [`Selection::save`] writes the list it
//! reads with the user's edits applied, and drops a path only when it was saved at the scan and that scan, holding every file, had none for it: a path another writer saved after the scan stays.

use crate::{Mismatch, Pending, MAX_ENTRIES};
use dkrt_sdk::{SEL_CEIL, SEL_PATH};

#[cfg(test)]
pub(crate) mod tests;

mod saved_list;
mod scan;

pub use saved_list::SavedList;
pub use scan::Scan;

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

/// What YES on an unticked module did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Done,
    /// It does not fit next to the ticked ones.
    DoesNotFit,
    /// Its store path does not fit a path of the selection, so it could never be saved.
    PathTooLong,
}

pub struct Selection {
    /// The card and the saved selection were read: only then is anything saved.
    read: bool,
    count: usize,
    /// The pending selection: 1 for a ticked module.
    ticked: [u8; MAX_ENTRIES],
    saved: [u8; MAX_ENTRIES],
    /// 1 when the runtime has the module loaded, 2 while its DSP part still loads.
    loaded: [u8; MAX_ENTRIES],
    /// 1 when the module's store path is too long to be saved.
    unsavable: [u8; MAX_ENTRIES],
    /// The saved paths of the load that a whole scan had no file for, the first `gone_count`: what a save may drop.
    gone: [[u8; SEL_PATH]; SEL_CEIL],
    gone_count: usize,
}

impl Selection {
    pub const fn new() -> Selection {
        Selection {
            read: false,
            count: 0,
            ticked: [0; MAX_ENTRIES],
            saved: [0; MAX_ENTRIES],
            loaded: [0; MAX_ENTRIES],
            unsavable: [0; MAX_ENTRIES],
            gone: [[0; SEL_PATH]; SEL_CEIL],
            gone_count: 0,
        }
    }

    /// The card or the saved selection could not be read: the list holds nothing, and nothing is saved.
    pub fn unread(&mut self) {
        *self = Selection::new();
    }

    /// Whether [`Selection::save`] writes: false until a scan and the saved selection were read.
    pub fn savable(&self) -> bool {
        self.read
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

    /// Checks or unchecks module `i`. A module that is checked is unchecked (a saved one that is not loaded counts as unchecked for its mark, so YES unticks it). Ticking is refused for a path
    /// that could not be saved, then asks `fits` with the ticks as they would be; a refusal leaves the state as it was.
    pub fn toggle(&mut self, i: usize, fits: impl FnOnce(*const u8) -> bool) -> Toggle {
        if i >= self.count {
            return Toggle::Done;
        }
        if self.ticked[i] != 0 {
            self.ticked[i] = 0;
            return Toggle::Done;
        }
        if self.unsavable[i] != 0 {
            return Toggle::PathTooLong;
        }
        self.ticked[i] = 1;
        if fits(self.ticked.as_ptr()) {
            return Toggle::Done;
        }
        self.ticked[i] = 0;
        Toggle::DoesNotFit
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
        self.gone_count = 0;
    }

    /// Whether module `i` is ticked.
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
