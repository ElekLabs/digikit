//! [`SavedList`]: the store's list of saved paths, the effect [`Selection::read`] reads and [`Selection::save`] rewrites.

use super::{Scan, Selection};
use crate::MAX_ENTRIES;
use dkrt_sdk::{E_NOT_FOUND, OK, SEL_CEIL, SEL_PATH};

/// The saved selection as the runtime keeps it (`dkrt_selection_*`): the paths are NUL ended; a negative code is a refusal.
pub trait SavedList {
    /// The number of saved paths.
    fn count(&mut self) -> i32;
    /// Path `k` into `out`: `OK` or the error.
    fn path(&mut self, k: u32, out: &mut [u8; SEL_PATH]) -> i32;
    /// A new draft, which `commit` makes the saved selection; a draft that is not committed changes nothing. A draft that was open is dropped, and a draft of no path holds no memory.
    fn begin(&mut self) -> i32;
    fn add(&mut self, path: &[u8; SEL_PATH]) -> i32;
    fn commit(&mut self) -> i32;
    /// Is there a file at `path`: `OK`, `E_NOT_FOUND`, or the error that kept the store from saying.
    fn file(&mut self, path: &[u8; SEL_PATH]) -> i32;
}

/// The row of `scan` (of its first `count`) whose store path is the NUL ended `path`.
fn row_of(scan: &impl Scan, count: usize, path: &[u8; SEL_PATH]) -> Option<usize> {
    let len = path.iter().position(|&b| b == 0).unwrap_or(SEL_PATH);
    (0..count).find(|&i| *scan.path(i) == path[..len])
}

impl Selection {
    /// Reads the saved list, before the scan that [`Selection::load`] takes: a path saved while the scan runs is then not taken as one of its modules. Drops what was held. `OK`, or the error of
    /// the list, after which nothing is held and nothing is saved.
    pub fn read(&mut self, list: &mut impl SavedList) -> i32 {
        *self = Selection::new();
        let saved = list.count();
        if saved < 0 {
            return saved;
        }
        let saved = (saved as usize).min(SEL_CEIL);
        for k in 0..saved {
            let r = list.path(k as u32, &mut self.stored[k]);
            if r != OK {
                return r;
            }
        }
        self.stored_count = Some(saved);
        OK
    }

    /// The state of a fresh scan: the ticks start as the saved ones. Holds nothing without a [`Selection::read`] that worked.
    pub fn load(&mut self, scan: &impl Scan) {
        let Some(saved) = self.stored_count.take() else {
            return;
        };
        let count = scan.count().min(MAX_ENTRIES);
        let cut = scan.cut();
        for k in 0..saved {
            if let Some(i) = row_of(scan, count, &self.stored[k]) {
                self.saved[i] = 1;
            } else if cut {
                self.hidden = true;
            }
        }
        self.read = true;
        self.count = count;
        self.ticked = self.saved;
        for i in 0..count {
            self.loaded[i] = scan.loaded(i);
            let long = if scan.path(i).len() >= SEL_PATH {
                super::UNSAVABLE
            } else {
                0
            };
            let unread = if scan.needs_unread(i) {
                super::NEEDS_UNREAD
            } else {
                0
            };
            self.flags[i] = long | unread;
        }
    }

    /// Writes the saved selection: the list as the store has it now, without the modules the user unticked and without the paths that have no file now (a store that cannot say keeps the
    /// path, and is not asked about the ones after it); then the ones the user ticked, in entry order. `scan` is the one given to [`Selection::load`]. `OK` (also when nothing was read, and nothing is written), or the first error, after which the saved list is as it was.
    pub fn save(&self, scan: &impl Scan, list: &mut impl SavedList) -> i32 {
        if !self.read {
            return OK;
        }
        let saved = list.count();
        if saved < 0 {
            return saved;
        }
        let mut r = list.begin();
        if r != OK {
            return r;
        }
        r = self.fill(scan, list, saved as u32);
        if r == OK {
            return list.commit();
        }
        // a draft that will not be committed gives its memory back
        list.begin();
        r
    }

    /// Adds to the open draft the `saved` paths of the list that stay, then the newly ticked ones: `OK` or the first error.
    fn fill(&self, scan: &impl Scan, list: &mut impl SavedList, saved: u32) -> i32 {
        let mut r = OK;
        let mut listed = [false; MAX_ENTRIES];
        // the store could not say once (a busy lock waits 3 s): every unlisted path from then on stays, unasked
        let mut unknown = false;
        for k in 0..saved {
            if r != OK {
                return r;
            }
            let mut path = [0; SEL_PATH];
            r = list.path(k, &mut path);
            if r != OK {
                return r;
            }
            let keep = match row_of(scan, self.count, &path) {
                Some(i) => {
                    listed[i] = true;
                    self.saved[i] == 0 || self.ticked[i] != 0
                }
                None if unknown => true,
                None => {
                    let there = list.file(&path);
                    unknown = there != OK && there != E_NOT_FOUND;
                    there != E_NOT_FOUND
                }
            };
            if keep {
                r = list.add(&path);
            }
        }
        for (i, &listed) in listed.iter().enumerate().take(self.count) {
            if r != OK {
                return r;
            }
            if self.ticked[i] != 0 && self.saved[i] == 0 && !listed {
                let from = scan.path(i);
                let mut path = [0; SEL_PATH];
                // a ticked row's path fits: toggle refuses one that does not
                let n = from.len().min(SEL_PATH - 1);
                path[..n].copy_from_slice(&from[..n]);
                r = list.add(&path);
            }
        }
        r
    }
}

#[cfg(test)]
pub(crate) mod tests;
