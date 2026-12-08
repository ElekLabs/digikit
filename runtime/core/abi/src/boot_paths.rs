//! `BootPaths`: the paths of the selection this boot loads, as the resident core hands them to the system package. The head record holds the first `SEL_V1_PATHS`; the rest are the
//! tail's, which follow each other `SEL_PATH` bytes apart in the block the boot reads them into (`BootSelection`). The package reads path `k` through this one view, whichever part holds it,
//! so a boot loads as many modules as the selection names, up to `BOOT_ROWS`.

use dkrt_sdk::{BOOT_ROWS, SEL_PATH, SEL_V1_PATHS};

#[derive(Clone, Copy)]
pub struct BootPaths {
    head: *const [u8; SEL_PATH],
    tail: *const u8,
    count: usize,
}

impl BootPaths {
    /// The paths of a selection of `count` paths (at most `BOOT_ROWS` are used): the head record's `head` and, for a selection past them, the tail's first path at `tail`. A tail that is
    /// not there (null) leaves the selection at the head's paths.
    pub fn new(head: &[[u8; SEL_PATH]; SEL_V1_PATHS], tail: *const u8, count: usize) -> BootPaths {
        let count = if tail.is_null() {
            count.min(SEL_V1_PATHS)
        } else {
            count.min(BOOT_ROWS)
        };
        BootPaths {
            head: head.as_ptr(),
            tail,
            count,
        }
    }

    /// The modules this boot loads.
    pub fn count(&self) -> usize {
        self.count
    }

    /// A selection that is the paths of `rec` alone (no tail).
    pub fn of_head(rec: &dkrt_sdk::sel::Record) -> BootPaths {
        BootPaths::new(&rec.paths, core::ptr::null(), rec.count as usize)
    }

    /// The tail's first path (null: the selection is the head's).
    pub fn tail(&self) -> *const u8 {
        self.tail
    }

    /// Path `k`, NUL terminated (a path has at most `SEL_PATH - 1` bytes); `None` at or past the count.
    ///
    /// # Safety
    /// The head and the tail the view was made of are alive.
    pub unsafe fn path(&self, k: usize) -> Option<*const u8> {
        if k >= self.count {
            None
        } else if k < SEL_V1_PATHS {
            Some(self.head.add(k) as *const u8)
        } else {
            Some(self.tail.add(SEL_PATH * (k - SEL_V1_PATHS)))
        }
    }
}

#[cfg(test)]
mod tests;
