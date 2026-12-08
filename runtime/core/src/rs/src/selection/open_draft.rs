//! `OpenDraft`: the one draft a host call at a time keeps open between `dkrt_selection_begin`, `_add` and `_commit` (the paged calls). The one-shot paths (`SELECT`, the menu's
//! save) build a `SelectionDraft` of their own and never touch this.

use super::draft::SelectionDraft;
use core::ptr::addr_of_mut;
use dkrt_sdk::{E_CONTEXT, OK};

static mut OPEN: Option<SelectionDraft> = None;

pub(crate) struct OpenDraft;

impl OpenDraft {
    fn slot() -> &'static mut Option<SelectionDraft> {
        unsafe { &mut *addr_of_mut!(OPEN) }
    }

    /// Start a draft; one that was open is dropped.
    pub(crate) fn begin(flags: u32) -> i32 {
        *Self::slot() = Some(SelectionDraft::begin(flags));
        OK
    }

    /// Add a NUL terminated `path` to the open draft: `E_CONTEXT` with none, else the status of `SelectionDraft::add`. A refused path leaves the draft open.
    pub(crate) unsafe fn add(path: *const u8) -> i32 {
        let Some(d) = Self::slot().as_mut() else {
            return E_CONTEXT;
        };
        let mut len = 0;
        while len < dkrt_sdk::SEL_PATH && *path.add(len) != 0 {
            len += 1;
        }
        match d.add(core::slice::from_raw_parts(path, len)) {
            Ok(()) => OK,
            Err(e) => e,
        }
    }

    /// Save the open draft and close it: `E_CONTEXT` with none. The draft is closed whatever the status.
    pub(crate) unsafe fn commit() -> i32 {
        match Self::slot().take() {
            Some(d) => d.commit(None),
            None => E_CONTEXT,
        }
    }
}
