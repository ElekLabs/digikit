//! `BootRow`: one module's row of the boot report, and the transitions of its state. The row is part of the module's `ModuleEntry` (`module::entry`), so it lives and dies with the
//! module's record; the boot loop keeps its rows in `BootRows` until the modules' records exist.
//!
//! A transition that does not start from the state it needs does nothing and answers `false`, so a late or repeated call cannot move a module backwards.
use crate::plan::Verdict;
use crate::state::{classify, NAME_LEN};
use dkrt_sdk::*;

/// The report of one module of the selection: state, load status, what the plan refused on, the missing module, the file name and the hash of the path it was selected with.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BootRow {
    result: i32,
    detail: [u32; 2],
    boot_path: u32,
    needs: [u8; NEEDS_LEN],
    name: [u8; NAME_LEN],
    state: u8,
    pad: [u8; 3],
}

impl BootRow {
    /// A module in the selection that nothing has happened to.
    pub const SELECTED: BootRow = BootRow {
        result: OK,
        detail: [0; 2],
        boot_path: 0,
        needs: [0; NEEDS_LEN],
        name: [0; NAME_LEN],
        state: STATE_SELECTED,
        pad: [0; 3],
    };

    pub fn state(&self) -> u8 {
        self.state
    }

    pub fn result(&self) -> i32 {
        self.result
    }

    pub fn detail(&self) -> [u32; 2] {
        self.detail
    }

    pub fn needs(&self) -> &[u8; NEEDS_LEN] {
        &self.needs
    }

    /// The file name of the module's path (NUL padded).
    pub fn name(&self) -> &[u8; NAME_LEN] {
        &self.name
    }

    /// The hash of the full selection path the index had at the boot (0: none).
    pub fn boot_path(&self) -> u32 {
        self.boot_path
    }

    pub fn set_boot_path(&mut self, hash: u32) {
        self.boot_path = hash;
    }

    pub fn set_result(&mut self, code: i32) {
        self.result = code;
    }

    pub fn set_needs(&mut self, missing: &[u8; NEEDS_LEN]) {
        self.needs = *missing;
    }

    pub fn clear_needs(&mut self) {
        self.needs = [0; NEEDS_LEN];
    }

    /// The file name from `leaf` (the part of the path after the last `/`): at most `NAME_LEN - 1` bytes, NUL padded.
    pub fn set_name(&mut self, leaf: &[u8]) {
        self.name = name_of(leaf);
    }

    /// Move from `from` to `to`; false (and no change) when the row is not in `from`.
    fn step(&mut self, from: u8, to: u8) -> bool {
        if self.state == from {
            self.state = to;
            true
        } else {
            false
        }
    }

    /// The planner's verdict: PLANNED, or REFUSED with the reason's detail words.
    pub fn planned(&mut self, verdict: Verdict) -> bool {
        if let Verdict::Refused(why) = verdict {
            let moved = self.step(STATE_SELECTED, STATE_REFUSED);
            if moved {
                self.detail = why.detail();
            }
            moved
        } else {
            self.step(STATE_SELECTED, STATE_PLANNED)
        }
    }

    /// A live job starts to load the module again: INIT, the last attempt's result and detail cleared. The name and the path hash stay.
    pub fn restart(&mut self) {
        *self = BootRow {
            result: OK,
            detail: [0; 2],
            needs: [0; NEEDS_LEN],
            state: STATE_INIT,
            ..*self
        };
    }

    /// The loader starts the module.
    pub fn init(&mut self) -> bool {
        self.step(STATE_PLANNED, STATE_INIT)
    }

    /// The load returned `code`: ACTIVE, DSP_LOADING or FAILED.
    pub fn finished(&mut self, code: i32) -> bool {
        self.step(STATE_INIT, classify(code))
    }

    /// The load of a module that was placed (a live job: the row starts at INIT) returned `code`, with the missing module of an import error: the row's end state,
    /// whatever it was before.
    pub fn loaded(&mut self, code: i32, missing: &[u8; NEEDS_LEN]) {
        self.state = classify(code);
        self.result = code;
        self.needs = if code == E_IMPORT {
            *missing
        } else {
            [0; NEEDS_LEN]
        };
    }

    /// The DSP part ended with `code`: ACTIVE or FAILED.
    pub fn dsp_done(&mut self, code: i32) -> bool {
        self.step(
            STATE_DSP_LOADING,
            if code == OK {
                STATE_ACTIVE
            } else {
                STATE_FAILED
            },
        )
    }

    /// The module was taken down after its load (a service it needs failed after the boot hook, or its own DSP part): FAILED. True when it was ACTIVE, DSP_LOADING or
    /// UNLOADED (the take-down itself had already demoted its record: the failure is what the row should say). The caller fixes the count of loaded modules when the row was ACTIVE.
    pub fn taken_down(&mut self) -> bool {
        self.step(STATE_ACTIVE, STATE_FAILED)
            || self.step(STATE_DSP_LOADING, STATE_FAILED)
            || self.step(STATE_UNLOADED, STATE_FAILED)
    }

    /// The module's package is held until a restart. A row that had failed already says that now; any other goes FAILED by [`BootRow::taken_down`].
    pub fn held(&mut self) {
        if self.state == STATE_FAILED {
            self.result = E_RELOAD_RETAINED;
        }
    }

    /// A held package is gone after all: the module is not loaded and nothing asks for a restart.
    pub fn released(&mut self) {
        if self.state == STATE_FAILED && self.result == E_RELOAD_RETAINED {
            self.state = STATE_UNLOADED;
            self.result = OK;
        }
    }

    /// An unload took the module down: UNLOADED when it was ACTIVE. A row in any other state stays as it is (a module that failed stays failed, one that was still loading is
    /// settled by the report of its load).
    pub fn unloaded(&mut self) -> bool {
        self.step(STATE_ACTIVE, STATE_UNLOADED)
    }

    /// Safe mode: SELECTED becomes SKIPPED.
    pub fn skipped(&mut self) -> bool {
        self.step(STATE_SELECTED, STATE_SKIPPED)
    }
}

/// The file name for `leaf`: at most `NAME_LEN - 1` bytes, NUL padded.
pub fn name_of(leaf: &[u8]) -> [u8; NAME_LEN] {
    let mut out = [0u8; NAME_LEN];
    let n = if leaf.len() < NAME_LEN - 1 {
        leaf.len()
    } else {
        NAME_LEN - 1
    };
    out[..n].copy_from_slice(&leaf[..n]);
    out
}

/// The file name of the NUL terminated selection path at `path` (at most `SEL_PATH` bytes): the part after the last `/`.
///
/// # Safety
/// `path` is NUL terminated or valid for `SEL_PATH` bytes.
pub unsafe fn path_leaf<'a>(path: *const u8) -> &'a [u8] {
    leaf_of(core::slice::from_raw_parts(
        path,
        crate::mem::cstr_len(path, SEL_PATH),
    ))
}

/// The part of `path` after the last `/`, up to its first NUL.
pub fn leaf_of(path: &[u8]) -> &[u8] {
    let end = path.iter().position(|&b| b == 0).unwrap_or(path.len());
    let path = &path[..end];
    let at = path.iter().rposition(|&b| b == b'/').map_or(0, |i| i + 1);
    &path[at..]
}

#[cfg(test)]
mod tests;
