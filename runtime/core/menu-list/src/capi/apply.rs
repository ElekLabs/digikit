//! The C boundary of the pending selection and of an apply (`runtime/apps/digikit-menu/src/dkm_apply.h` declares it): plain functions over a [`Selection`] and an [`ApplyRun`] that the one place that
//! links them owns ([`export_c_api!`](crate::export_c_api)).

use super::CEntry;
use crate::{
    ApplyRun, ApplyStep, Busy, Jobs, Leave, Mismatch, Pending, Plan, SavedList, Scan, Selection,
    Toggle, PATH_LEN,
};
use dkrt_sdk::{OK, SEL_PATH};

#[cfg(test)]
mod tests;

/// `DKM_LEAVE_*` of the header.
pub mod leave_result {
    pub const CLOSE: u32 = 0;
    pub const ASK: u32 = 1;
    pub const ASK_RESTART: u32 = 2;
}

/// `DKM_PLAN_*` of the header.
pub mod plan_result {
    pub const RESTART: u32 = 0;
    pub const NOTHING: u32 = 1;
    pub const RUN: u32 = 2;
}

/// `DKM_STEP_*` of the header.
pub mod step_result {
    pub const IDLE: u32 = 0;
    pub const RUNNING: u32 = 1;
    pub const CHANGED: u32 = 2;
    pub const NEXT: u32 = 3;
    pub const DONE: u32 = 4;
    pub const FAILED: u32 = 5;
}

/// The menu's live job (`dkm_jobs` of the header).
#[repr(C)]
pub struct CJobs {
    pub start: unsafe extern "C" fn(ctx: *mut u8, op: u32, path: *const u8) -> i32,
    /// 1 with the result of the queued job written, 0 while it runs.
    pub finished: unsafe extern "C" fn(ctx: *mut u8, result: *mut i32) -> i32,
    pub ctx: *mut u8,
}

impl Jobs for &CJobs {
    fn start(&mut self, op: u32, path: &[u8; PATH_LEN]) -> i32 {
        // SAFETY: the C functions take the ctx they came with; the path is NUL ended
        unsafe { (self.start)(self.ctx, op, path.as_ptr()) }
    }

    fn finished(&mut self) -> Option<i32> {
        let mut result = 0;
        // SAFETY: as above; `result` is valid for the write
        (unsafe { (self.finished)(self.ctx, &mut result) } != 0).then_some(result)
    }
}

/// `DKM_TOGGLE_*` of the header.
pub mod toggle_result {
    pub const DOES_NOT_FIT: u32 = 0;
    pub const DONE: u32 = 1;
    pub const PATH_TOO_LONG: u32 = 2;
}

/// The menu's last scan (`dkm_scan` of the header).
#[repr(C)]
pub struct CScan {
    pub count: u32,
    /// The NUL ended store path of row `i`, at most [`PATH_LEN`] bytes with the NUL.
    pub path: unsafe extern "C" fn(ctx: *mut u8, i: u32) -> *const u8,
    /// One byte per row: 0, 1 loaded or 2 loading. Read by the load only.
    pub loaded: *const u8,
    /// Not 0 when row `i` is loadable and its needs could not be read. Read by the load only.
    pub needs_unread: unsafe extern "C" fn(ctx: *mut u8, i: u32) -> u32,
    /// Not 0 when the card may hold modules that the scan does not show.
    pub cut: u32,
    pub ctx: *mut u8,
}

/// The bytes of the NUL ended path at `p`, at most `PATH_LEN - 1`.
unsafe fn path_bytes<'a>(p: *const u8) -> &'a [u8] {
    let mut n = 0;
    while n < PATH_LEN - 1 && *p.add(n) != 0 {
        n += 1;
    }
    core::slice::from_raw_parts(p, n)
}

impl Scan for &CScan {
    fn count(&self) -> usize {
        self.count as usize
    }

    fn path(&self, i: usize) -> &[u8] {
        // SAFETY: the C function takes the ctx it came with and gives a NUL ended path that stays valid while the scan does
        unsafe { path_bytes((self.path)(self.ctx, i as u32)) }
    }

    fn loaded(&self, i: usize) -> u8 {
        // SAFETY: one byte per row
        unsafe { *self.loaded.add(i) }
    }

    fn needs_unread(&self, i: usize) -> bool {
        // SAFETY: the C function takes the ctx it came with
        unsafe { (self.needs_unread)(self.ctx, i as u32) != 0 }
    }

    fn cut(&self) -> bool {
        self.cut != 0
    }
}

/// The menu's saved selection (`dkm_saved_list` of the header).
#[repr(C)]
pub struct CSavedList {
    pub count: unsafe extern "C" fn(ctx: *mut u8) -> i32,
    pub path: unsafe extern "C" fn(ctx: *mut u8, k: u32, out: *mut u8) -> i32,
    pub begin: unsafe extern "C" fn(ctx: *mut u8) -> i32,
    pub add: unsafe extern "C" fn(ctx: *mut u8, path: *const u8) -> i32,
    pub commit: unsafe extern "C" fn(ctx: *mut u8) -> i32,
    pub file: unsafe extern "C" fn(ctx: *mut u8, path: *const u8) -> i32,
    pub ctx: *mut u8,
}

// SAFETY of each call: the C functions take the ctx they came with; `out` and `path` are SEL_PATH bytes
impl SavedList for &CSavedList {
    fn count(&mut self) -> i32 {
        unsafe { (self.count)(self.ctx) }
    }

    fn path(&mut self, k: u32, out: &mut [u8; SEL_PATH]) -> i32 {
        unsafe { (self.path)(self.ctx, k, out.as_mut_ptr()) }
    }

    fn begin(&mut self) -> i32 {
        unsafe { (self.begin)(self.ctx) }
    }

    fn add(&mut self, path: &[u8; SEL_PATH]) -> i32 {
        unsafe { (self.add)(self.ctx, path.as_ptr()) }
    }

    fn commit(&mut self) -> i32 {
        unsafe { (self.commit)(self.ctx) }
    }

    fn file(&mut self, path: &[u8; SEL_PATH]) -> i32 {
        unsafe { (self.file)(self.ctx, path.as_ptr()) }
    }
}

/// `dkm_selection_read`: `OK` or the error of the saved list.
///
/// # Safety
/// `s` and `list` are live.
pub unsafe fn read(s: *mut Selection, list: *const CSavedList) -> i32 {
    (*s).read(&mut &*list)
}

/// `dkm_selection_load`.
///
/// # Safety
/// `s` and `scan` are live.
pub unsafe fn load(s: *mut Selection, scan: *const CScan) {
    (*s).load(&&*scan)
}

/// `dkm_selection_save`: `OK` or the first error. After a write, `edited` hears each row the user changed: its store path and whether it is ticked now.
///
/// # Safety
/// As [`load`].
pub unsafe fn save(
    s: *const Selection,
    scan: *const CScan,
    list: *const CSavedList,
    edited: unsafe fn(&[u8], bool),
) -> i32 {
    let scan = &*scan;
    let status = (*s).save(&scan, &mut &*list);
    if status == OK {
        for (i, ticked) in (*s).edits() {
            edited(scan.path(i), ticked);
        }
    }
    status
}

/// `dkm_selection_toggle`: a `DKM_TOGGLE_*`; a refusal changed nothing.
///
/// # Safety
/// `s` is live; `fits` takes `ctx` and the ticks.
pub unsafe fn toggle(
    s: *mut Selection,
    i: u32,
    fits: unsafe extern "C" fn(*mut u8, *const u8) -> i32,
    ctx: *mut u8,
) -> u32 {
    let done = (*s).toggle(i as usize, |ticked| fits(ctx, ticked) != 0);
    // compares, not a `match`: see [`super`]
    if done == Toggle::Done {
        toggle_result::DONE
    } else if done == Toggle::PathTooLong {
        toggle_result::PATH_TOO_LONG
    } else {
        toggle_result::DOES_NOT_FIT
    }
}

/// `dkm_selection_entry`: what the selection and the run know of module `i` at `path`, into `out`; returns its check mark.
///
/// # Safety
/// `s`, `run` and `out` are live; `path` points at `len` bytes.
pub unsafe fn entry(
    s: *const Selection,
    run: *const ApplyRun,
    i: u32,
    path: *const u8,
    len: u32,
    out: *mut CEntry,
) -> u32 {
    let (s, run, i) = (&*s, &*run, i as usize);
    let path = core::slice::from_raw_parts(path, len as usize);
    let loading = s.is_loading(i).then_some(Busy::Loading);
    let busy = run.busy(path).or(loading);
    // a module the run still has a job for reads as that change, not as saved and not loaded yet
    let job = run.job_of(path);
    let pending = job.unwrap_or_else(|| s.pending(i));
    let mismatch = if job.is_some() {
        Mismatch::None
    } else {
        s.mismatch(i)
    };
    (*out).loaded = u8::from(s.is_loaded(i));
    // compares, not a `match`: see [`super`]
    (*out).pending = if pending == Pending::Load {
        1
    } else if pending == Pending::Unload {
        2
    } else {
        0
    };
    (*out).mismatch = if mismatch == Mismatch::NotLoaded {
        1
    } else if mismatch == Mismatch::UnloadsAtRestart {
        2
    } else {
        0
    };
    (*out).busy = if busy == Some(Busy::Waiting) {
        1
    } else if busy == Some(Busy::Loading) {
        2
    } else if busy == Some(Busy::Unloading) {
        3
    } else {
        0
    };
    if job.is_some() {
        u32::from(job == Some(Pending::Load))
    } else {
        u32::from(s.checked(i))
    }
}

/// `dkm_selection_leave`: what NO does, and the number of changes into `n`.
///
/// # Safety
/// `s` is live; `n` is valid for a write.
pub unsafe fn leave(s: *const Selection, safe: u32, n: *mut u32) -> u32 {
    *n = (*s).changes();
    let leave = (*s).leave(safe != 0);
    if leave == Leave::Close {
        leave_result::CLOSE
    } else if matches!(leave, Leave::Ask(_)) {
        leave_result::ASK
    } else {
        leave_result::ASK_RESTART
    }
}

/// `dkm_apply_plan`: `path(ctx, i)` is the NUL ended store path of module `i`.
///
/// # Safety
/// `run` and `s` are live; `path` gives NUL ended paths that stay valid for the call.
pub unsafe fn plan(
    run: *mut ApplyRun,
    s: *const Selection,
    safe: u32,
    path: unsafe extern "C" fn(*mut u8, u32) -> *const u8,
    ctx: *mut u8,
) -> u32 {
    let plan = (*run).plan(&*s, safe != 0, |i| path_bytes(path(ctx, i as u32)));
    if plan == Plan::Restart {
        plan_result::RESTART
    } else if plan == Plan::Nothing {
        plan_result::NOTHING
    } else {
        plan_result::RUN
    }
}

/// `dkm_apply_poll`: one pass; the failure's code into `code` for `DKM_STEP_FAILED`.
///
/// # Safety
/// `run` and `jobs` are live; `code` is valid for a write.
pub unsafe fn poll(run: *mut ApplyRun, jobs: *const CJobs, code: *mut i32) -> u32 {
    let step = (*run).poll(&mut &*jobs);
    *code = 0;
    if step == ApplyStep::Idle {
        step_result::IDLE
    } else if step == ApplyStep::Running {
        step_result::RUNNING
    } else if step == ApplyStep::Changed {
        step_result::CHANGED
    } else if step == ApplyStep::Next {
        step_result::NEXT
    } else if step == ApplyStep::Done {
        step_result::DONE
    } else {
        if let ApplyStep::Failed(c) = step {
            *code = c;
        }
        step_result::FAILED
    }
}

/// `dkm_apply_path`: the job's path, or null.
///
/// # Safety
/// `run` is live.
pub unsafe fn path(run: *const ApplyRun) -> *const u8 {
    (*run).path().map_or(core::ptr::null(), |p| p.as_ptr())
}
