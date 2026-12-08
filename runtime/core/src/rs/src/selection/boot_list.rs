//! `BootSelection`: the selection this boot loads, as the record and its tail give it. The head's paths are the record's; a tail the record names is read into a block of the arena
//! for the length of the load and checked against the head. A tail that cannot be used does not stop the boot: it loads what the head holds and the boot logs why.

use dkrt_abi::boot_paths::BootPaths;
use super::path_list::PathList;
use crate::dlog;
use dkrt_sdk::sel::Record;
use dkrt_sdk::{logk, OK};

pub(crate) struct BootSelection {
    /// The record the boot started from: the first `SEL_V1_PATHS` paths are its.
    head: Record,
    list: PathList,
    /// The paths the record names: the head's, and the tail's when it was read.
    count: usize,
    /// Why the tail the head names could not be used (`OK`: none was named or it was read).
    tail_status: i32,
}

impl BootSelection {
    /// Read the tail `head` names, if any. Takes the arena block only for a head with a tail.
    pub(crate) unsafe fn load(head: &Record) -> BootSelection {
        if head.tail_ref().is_none() {
            return BootSelection { head: *head, list: PathList::empty(), count: head.count as usize, tail_status: OK };
        }
        let (list, status) = PathList::of_record(head);
        let count = list.count();
        BootSelection { head: *head, list, count, tail_status: status.err().unwrap_or(OK) }
    }

    /// The paths this boot loads, for the package: the head's and the tail's, up to the rows the boot has. The view lives as long as the selection.
    pub(crate) fn paths(&self) -> BootPaths {
        BootPaths::new(&self.head.paths, self.list.tail_base(), self.count)
    }

    /// The paths the selection names, whether or not this boot loads them all.
    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// Path `k` of the selection (NUL padded), from the head or the tail; `None` at or past the count, and for a head path of a selection with no tail block (the record has them).
    pub(crate) unsafe fn path(&self, k: usize) -> Option<&[u8; dkrt_sdk::SEL_PATH]> {
        self.list.path(k)
    }

    /// Log what the boot cannot load: `loaded` of the `count` paths (the rows it has), and the tail's status when it is not OK.
    pub(crate) unsafe fn log(&self, loaded: usize) {
        if self.tail_status != OK {
            dlog::ev(logk::SEL_LONG, logk::F_ERROR, [self.count as u32, loaded as u32, self.tail_status as u32, 0, 0]);
        } else if self.count > loaded {
            dlog::ev(logk::SEL_LONG, dlog::INFO, [self.count as u32, loaded as u32, 0, 0, 0]);
        }
    }

    /// Give the block back (the load is done).
    pub(crate) fn release(self) {}
}
