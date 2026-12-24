//! [`SavedList`]: the store's list of saved paths, the effect [`Selection::load`] reads and [`Selection::save`] rewrites.

use super::{Scan, Selection};
use crate::MAX_ENTRIES;
use dkrt_sdk::{OK, SEL_CEIL, SEL_PATH};

/// The saved selection as the runtime keeps it (`dkrt_selection_*`): the paths are NUL ended; a negative code is a refusal.
pub trait SavedList {
    /// The number of saved paths.
    fn count(&mut self) -> i32;
    /// Path `k` into `out`: `OK` or the error.
    fn path(&mut self, k: u32, out: &mut [u8; SEL_PATH]) -> i32;
    /// A new draft, which `commit` makes the saved selection; a draft that is not committed changes nothing.
    fn begin(&mut self) -> i32;
    fn add(&mut self, path: &[u8; SEL_PATH]) -> i32;
    fn commit(&mut self) -> i32;
}

/// The row of `scan` (of its first `count`) whose store path is the NUL ended `path`.
fn row_of(scan: &impl Scan, count: usize, path: &[u8; SEL_PATH]) -> Option<usize> {
    let len = path.iter().position(|&b| b == 0).unwrap_or(SEL_PATH);
    (0..count).find(|&i| *scan.path(i) == path[..len])
}

impl Selection {
    /// The state of a fresh scan: the ticks start as the saved ones. `OK`, or the error of the saved list, after which nothing is held and nothing is saved.
    pub fn load(&mut self, scan: &impl Scan, list: &mut impl SavedList) -> i32 {
        *self = Selection::new();
        let count = scan.count().min(MAX_ENTRIES);
        let saved = list.count();
        if saved < 0 {
            return saved;
        }
        let whole = scan.total().is_some_and(|total| total <= count);
        for k in 0..saved as u32 {
            let mut path = [0; SEL_PATH];
            let r = list.path(k, &mut path);
            if r != OK {
                self.unread();
                return r;
            }
            match row_of(scan, count, &path) {
                Some(i) => self.saved[i] = 1,
                // a path past the store's own ceiling is not recorded, so a save keeps it
                None if whole && self.gone_count < SEL_CEIL => {
                    self.gone[self.gone_count] = path;
                    self.gone_count += 1;
                }
                None => {}
            }
        }
        self.read = true;
        self.count = count;
        self.ticked = self.saved;
        for i in 0..count {
            self.loaded[i] = scan.loaded(i);
            self.unsavable[i] = u8::from(scan.path(i).len() >= SEL_PATH);
        }
        OK
    }

    /// Writes the saved selection: the list as the store has it now, without the modules the user unticked and without the files that were gone at the load; then the ones the user ticked,
    /// in entry order. `scan` is the one given to [`Selection::load`]. `OK` (also when nothing was read, and nothing is written), or the first error, after which the saved list is as it was.
    pub fn save(&self, scan: &impl Scan, list: &mut impl SavedList) -> i32 {
        if !self.read {
            return OK;
        }
        let saved = list.count();
        if saved < 0 {
            return saved;
        }
        let mut r = list.begin();
        let mut listed = [false; MAX_ENTRIES];
        for k in 0..saved as u32 {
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
                None => !self.gone[..self.gone_count].contains(&path),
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
        if r == OK {
            r = list.commit();
        }
        r
    }
}

#[cfg(test)]
pub(crate) mod tests;
