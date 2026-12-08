//! The mailbox commands that carry a selection.

use crate::platform::cstr_len;
use crate::selection::SelectionDraft;
use dkrt_sdk::*;

/// `CMD_SELECT` / `CMD_SELECT_ONE`: the mailbox argument is a list of NUL-terminated paths ended by an empty one. `copy` 0 or 1
/// writes that copy only; 2 writes both.
pub(crate) unsafe fn mailbox_select(arg: *const u8, copy: u32) -> i32 {
    if copy > 2 {
        return E_SEL_COUNT;
    }
    let mut draft = SelectionDraft::begin(0);
    let mut p = 0usize;
    loop {
        let len = cstr_len(arg.add(p), 95 - p.min(95));
        if len == 0 {
            break;
        }
        if let Err(e) = draft.add(core::slice::from_raw_parts(arg.add(p), len)) {
            return e;
        }
        p += len + 1;
        if p >= 95 {
            break;
        }
    }
    draft.commit(if copy == 2 { None } else { Some(copy) })
}
