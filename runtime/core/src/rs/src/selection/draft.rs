//! `SelectionDraft`: a selection being written. Paths are added one at a time (`add`), then `commit` saves them: the head copies as the card has always held them and, for a
//! selection longer than the head holds, the tail file first. The order is what keeps the old or the new selection whole through a cut write:
//!
//! 1. the paths are all checked as they are added, so a refused path writes nothing;
//! 2. the saved record is read (`E_READ` stops here);
//! 3. the tail goes to the slot the saved head does not name, so the old head still finds its own tail;
//! 4. the head copies follow, the one that is not the only valid copy first.
//!
//! A draft that is dropped gives its block back.

use super::copies::{current, first_write, write_copy, Choice};
use super::path_list::PathList;
use super::tail_file::TailFile;
use crate::dlog;
use crate::platform::PLATFORM;
use dkrt_sdk::sel::{self, Record};
use dkrt_sdk::*;

pub(crate) struct SelectionDraft {
    list: PathList,
    flags: u32,
}

impl SelectionDraft {
    /// A draft of no path. `flags`: only the safe-once bit is kept.
    pub(crate) const fn begin(flags: u32) -> SelectionDraft {
        SelectionDraft {
            list: PathList::empty(),
            flags: flags & sel::FLAG_SAFE_ONCE,
        }
    }

    /// A draft that starts as the saved selection (its safe-once flag too): `E_READ` when the record or the tail cannot be read.
    pub(crate) unsafe fn of_saved() -> Result<SelectionDraft, i32> {
        let head = match current() {
            Choice::Use { record, .. } => record,
            Choice::Empty => Record::empty(),
            Choice::Unreadable => return Err(E_READ),
        };
        let (list, tail) = PathList::of_record(&head);
        match tail {
            Ok(()) => Ok(SelectionDraft {
                list,
                flags: head.flags & sel::FLAG_SAFE_ONCE,
            }),
            Err(E_NOMEM) => Err(E_NOMEM),
            Err(_) => Err(E_READ),
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.list.count()
    }

    /// Path `k` of the draft (NUL padded); `None` at or past the count.
    pub(crate) unsafe fn path(&self, k: usize) -> Option<&[u8; SEL_PATH]> {
        self.list.path(k)
    }

    pub(crate) unsafe fn contains(&self, path: &[u8]) -> bool {
        self.list.contains(path)
    }

    /// Add `path` (no NUL) at the end: `E_SEL_PATH`, `E_SEL_COUNT` or `E_NOMEM` (`PathList::push`).
    pub(crate) unsafe fn add(&mut self, path: &[u8]) -> Result<(), i32> {
        self.list.push(path)
    }

    /// Save the draft: both head copies, or only copy `only` (a power cut between the two writes, as `CMD_SELECT_ONE` makes it). `OK` when the card holds the draft as the current selection,
    /// else the first write that failed, and the selection is the one of before.
    pub(crate) unsafe fn commit(mut self, only: Option<u32>) -> i32 {
        let choice = current();
        let cur = match choice {
            Choice::Use { record, .. } => record,
            Choice::Empty => Record::empty(),
            Choice::Unreadable => return E_READ,
        };
        let n = self.list.count();
        let tail = match self.write_tail(&cur) {
            Ok(t) => t,
            Err(e) => return e,
        };
        let r = sel::next_record(
            &cur,
            self.flags,
            n.min(SEL_V1_PATHS) as u32,
            self.list.head_paths(),
        )
        .with_tail(tail);
        dlog::ev(
            logk::MENU,
            dlog::INFO,
            [logk::MENU_SELECT, n as u32, 0, 0, 0],
        );
        let wrote = Self::write_heads(&choice, only, &r);
        if wrote == OK {
            return OK;
        }
        // the save is done as soon as one copy of it is the current one: the card is asked, so that the status never says otherwise
        match current() {
            Choice::Use { record, .. } if record.seq == r.seq => OK,
            _ => wrote,
        }
    }

    /// Step 3: the tail of a draft longer than the head holds goes to the slot the saved head does not name. `Ok(None)`: the draft fits the head and has no tail.
    unsafe fn write_tail(&mut self, saved: &Record) -> Result<Option<sel::TailRef>, i32> {
        let slot = saved.tail_ref().map_or(0, |t| 1 - t.slot);
        let Some((tail, bytes, len)) = self.list.seal_tail(slot) else {
            return Ok(None);
        };
        match TailFile::write(slot, bytes, len) {
            OK => Ok(Some(tail)),
            e => Err(e),
        }
    }

    /// Step 4: the head copies.
    unsafe fn write_heads(choice: &Choice, only: Option<u32>, r: &Record) -> i32 {
        if let Some(i) = only {
            return write_copy(&PLATFORM, i, r);
        }
        let first = first_write(choice);
        let e = write_copy(&PLATFORM, first, r);
        if e != OK {
            return e;
        }
        write_copy(&PLATFORM, 1 - first, r)
    }
}

#[cfg(test)]
mod tests;
