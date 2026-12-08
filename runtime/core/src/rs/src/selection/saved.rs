//! `SavedSelection`: the selection on the card as the C ABI reads and writes it. The old calls (`dkrt_selection_get` and `_set`, a `DkrtSelection` of `SEL_V1_PATHS` paths) and the
//! paged ones (`count`, `path`) read the same record; every write goes through a `SelectionDraft`.

use super::copies::{current, Choice};
use super::draft::SelectionDraft;
use dkrt_sdk::sel::{self, Record};
use dkrt_sdk::*;

pub(crate) struct SavedSelection;

impl SavedSelection {
    /// `dkrt_selection_get`: the first `SEL_V1_PATHS` paths and the safe-once flag, with `SEL_MORE` when the selection has more.
    pub(crate) unsafe fn get(out: *mut DkrtSelection) -> i32 {
        let head = match current() {
            Choice::Use { record, .. } => record,
            Choice::Empty => Record::empty(),
            Choice::Unreadable => return E_READ,
        };
        let o = &mut *out;
        o.count = head.count;
        o.flags = head.flags & sel::FLAG_SAFE_ONCE | if head.tail_ref().is_some() { SEL_MORE } else { 0 };
        o.paths = head.paths;
        OK
    }

    /// `dkrt_selection_count`: the paths of the selection, the tail's too.
    pub(crate) unsafe fn count() -> i32 {
        match SelectionDraft::of_saved() {
            Ok(d) => d.count() as i32,
            Err(e) => e,
        }
    }

    /// `dkrt_selection_path`: path `index` into `out` (`SEL_PATH` bytes).
    pub(crate) unsafe fn path(index: u32, out: *mut u8) -> i32 {
        match SelectionDraft::of_saved() {
            Ok(d) => match d.path(index as usize) {
                Some(p) => {
                    core::ptr::copy_nonoverlapping(p.as_ptr(), out, SEL_PATH);
                    OK
                }
                None => E_NOT_FOUND,
            },
            Err(e) => e,
        }
    }

    /// The draft of an old-API selection: `E_SEL_COUNT` for a selection that holds more than the record does (`SEL_MORE`, or a count past `SEL_V1_PATHS`), `E_SEL_PATH` for a bad path.
    unsafe fn draft_of(s: &DkrtSelection) -> Result<SelectionDraft, i32> {
        if s.flags & SEL_MORE != 0 {
            return Err(E_SEL_COUNT);
        }
        let r = sel::check_count(s.count);
        if r != OK {
            return Err(r);
        }
        let mut d = SelectionDraft::begin(s.flags);
        for k in 0..s.count as usize {
            let len = s.paths[k].iter().position(|&c| c == 0).ok_or(E_SEL_PATH)?;
            d.add(&s.paths[k][..len])?;
        }
        Ok(d)
    }

    /// `dkrt_selection_set`: both head copies, A then B (B first when A is the only valid copy), with the next sequence number. The boot counter carries over; the tail reference does not.
    pub(crate) unsafe fn set(s: *const DkrtSelection) -> i32 {
        match Self::draft_of(&*s) {
            Ok(d) => d.commit(None),
            Err(e) => e,
        }
    }

    /// `CMD_SELECT_ONE`: write copy `i` only, with the next sequence number (the state of a power cut between the two writes).
    pub(crate) unsafe fn set_one(i: u32, s: *const DkrtSelection) -> i32 {
        let e = sel::check_one((*s).count, i);
        if e != OK {
            return e;
        }
        match Self::draft_of(&*s) {
            Ok(d) => d.commit(Some(i)),
            Err(e) => e,
        }
    }

    /// `CoreApi::selection_add`: the saved selection with `path` added at the end, written as `set` writes it (no write when the path is in it already). `E_READ` when the record cannot be
    /// read, `E_SEL_PATH` for a path that no selection entry can hold, `E_SEL_COUNT` when all `SEL_CEIL` places are taken.
    pub(crate) unsafe fn add(path: &[u8]) -> i32 {
        let mut d = match SelectionDraft::of_saved() {
            Ok(d) => d,
            Err(e) => return e,
        };
        if d.contains(path) {
            return OK;
        }
        match d.add(path) {
            Ok(()) => d.commit(None),
            Err(e) => e,
        }
    }
}
