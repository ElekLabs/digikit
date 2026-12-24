//! The C boundary of the pending selection and of an apply (`runtime/apps/digikit-menu/src/dkm_apply.h` declares it): plain functions over a [`Selection`] and an [`ApplyRun`] that the one place that
//! links them owns ([`export_c_api!`](crate::export_c_api)).

use super::CEntry;
use crate::{ApplyRun, ApplyStep, Busy, Jobs, Leave, Mismatch, Pending, Plan, Selection, PATH_LEN};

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

/// `dkm_selection_load`.
///
/// # Safety
/// `s` is live; `saved` and `loaded` point at `n` bytes.
pub unsafe fn load(s: *mut Selection, n: u32, saved: *const u8, loaded: *const u8) {
    (*s).load(n as usize, |i| *saved.add(i) != 0, |i| *loaded.add(i));
}

/// `dkm_selection_toggle`: 0 when the module did not fit and nothing changed.
///
/// # Safety
/// `s` is live; `fits` takes `ctx` and the ticks.
pub unsafe fn toggle(
    s: *mut Selection,
    i: u32,
    fits: unsafe extern "C" fn(*mut u8, *const u8) -> i32,
    ctx: *mut u8,
) -> u32 {
    u32::from((*s).toggle(i as usize, |ticked| fits(ctx, ticked) != 0))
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
    let plan = (*run).plan(&*s, safe != 0, |i| {
        let p = path(ctx, i as u32);
        let mut n = 0;
        while n < PATH_LEN - 1 && *p.add(n) != 0 {
            n += 1;
        }
        core::slice::from_raw_parts(p, n)
    });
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
