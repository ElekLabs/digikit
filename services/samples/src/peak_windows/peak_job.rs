//! `PeakJob`: the one job in flight, which folds a window step by step off the UI task.
//!
//! The job's data is not in the owner. The worker task reads the request and writes the result and the cursor while the UI task may be inside the owner, so the data of a job is a
//! [`PeakJob`], one cell in [`PeakJobs`] (a static of the service file), and one phase word hands it between the tasks:
//!
//! ```text
//! Idle --start (UI)--> Posted --first step (worker)--> Running --end of the job (UI)--> Done --start (UI)--> Posted ...
//! ```
//!
//! The UI task touches a cell only in `Idle` and `Done`, the worker task only in `Posted` and `Running`; each phase is one aligned word store through a [`Handoff`] (a volatile `u32` with a release fence before the store and an acquire fence after a read). A new key while a
//! job runs goes to `next`; the old job is cancelled and, when its end arrives as a `PeakDone` event (`PeakWindows::finish`), the job for `next` starts. So there are never two jobs.
use crate::pool::store_pool::{Cut, BINS};
use crate::pool::window_source::WindowSource;
use core::cell::UnsafeCell;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::handoff::Handoff;
use dkrt_abi::store_reader::Run;
use dkrt_sdk::api::JobDoneFn;
use dkrt_sdk::sample_tracks::{Handle, PATH};
use dkrt_sdk::{E_BUSY, E_CONTRACT};

/// Most columns of one job: the bins of an overview.
const COLUMNS_MAX: usize = BINS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Key {
    pub(super) client: u32,
    pub(super) index: u32,
    pub(super) token: u32,
    pub(super) first: u32,
    pub(super) frames: u32,
    pub(super) columns: u32,
    /// 0: a window (`columns` equal parts); else the frames of one column (an overview).
    pub(super) width: u32,
}

impl Key {
    pub(super) fn is_window(&self) -> bool {
        self.width == 0
    }
}

/// A request: the key, a copy of the backing handle, the NUL-terminated path the adapter gets and the content hash of the file the entry was loaded from.
#[derive(Clone, Copy)]
pub(crate) struct WindowRequest {
    pub(super) key: Key,
    pub(super) handle: Handle,
    pub(super) path: [u8; PATH + 1],
    pub(super) stamp: u32,
}

pub(super) const KEY0: Key = Key {
    client: 0,
    index: 0,
    token: 0,
    first: 0,
    frames: 0,
    columns: 0,
    width: 0,
};

pub(super) const WINDOW_REQUEST0: WindowRequest = WindowRequest {
    key: KEY0,
    handle: Handle {
        id: 0,
        token: 0,
        base_l: 0,
        base_r: 0,
        frames: 0,
        rate: 0,
        channels: 0,
    },
    path: [0; PATH + 1],
    stamp: 0,
};

// ---- the job's cell, outside the owner ----------------------------------------------------------------------------------------------

/// No job: the UI task owns the cell.
const IDLE: u32 = 0;
/// Posted: the worker task owns the cell, its step has not run yet.
const POSTED: u32 = 1;
/// The worker task is in its steps.
const RUNNING: u32 = 2;
/// The job ended (the runtime called `end` in the UI task): the UI task owns the cell again.
const DONE: u32 = 3;

/// What the worker reads and writes (and the end's status), apart from the phase.
struct JobData {
    key: Key,
    handle: Handle,
    path: [u8; PATH + 1],
    /// The content hash of the entry's file.
    stamp: u32,
    /// What reads the frames (`None` only in a cell that never ran a job).
    source: Option<WindowSource>,
    /// `columns` pairs of int16 min, max; written by the worker.
    result: [i16; 2 * COLUMNS_MAX],
    /// The sectors of the file's reads; the worker's.
    run: Run,
    /// Next frame to read; written by the worker.
    cursor: u32,
    /// What the job ended with (`end`).
    status: i32,
    /// The steps in a row that found the store busy; the worker's.
    busy: u32,
}

/// The data of the job and the phase word that hands it between the UI task and the worker task. All-zero bytes are the idle cell (`.bss`).
pub struct PeakJob {
    phase: Handoff,
    data: UnsafeCell<JobData>,
}

// The phase word hands the data from one task to the other (see the module doc).
unsafe impl Sync for PeakJob {}

impl PeakJob {
    const fn new() -> PeakJob {
        PeakJob {
            phase: Handoff::new(),
            data: UnsafeCell::new(JobData {
                key: KEY0,
                handle: WINDOW_REQUEST0.handle,
                path: [0; PATH + 1],
                stamp: 0,
                source: None,
                result: [0; 2 * COLUMNS_MAX],
                run: Run::zeroed(),
                cursor: 0,
                status: 0,
                busy: 0,
            }),
        }
    }

    /// Fill the job with `req`, hand it to the worker task and post it; `done` is its end routine. The job id, or the error of `job_post` (no job is in flight then).
    #[inline]
    pub(super) fn start<C: CoreApi>(
        &self,
        core: &C,
        done: JobDoneFn,
        req: &WindowRequest,
        source: WindowSource,
    ) -> i32 {
        debug_assert!(
            matches!(self.phase.phase(), IDLE | DONE),
            "a job runs in this cell"
        );
        // SAFETY: in `Idle` and `Done` the cell is the UI task's; the phase store below is a release, so the worker sees these writes
        unsafe {
            let d = self.data.get();
            (*d).key = req.key;
            (*d).handle = req.handle;
            (*d).path = req.path;
            (*d).stamp = req.stamp;
            (*d).source = Some(source);
            addr_of_mut!((*d).result)
                .cast::<i16>()
                .write_bytes(0, 2 * req.key.columns as usize);
            (*d).cursor = req.key.first;
            (*d).busy = 0;
        }
        // the worker may run the step as soon as the runtime has the job: the phase goes first
        self.phase.publish(POSTED);
        // SAFETY: the core's job call; the cell is a static of the file that outlives the job
        let id =
            unsafe { core.job_post(0, Some(step), Some(done), self as *const PeakJob as *mut u8) };
        if id <= 0 {
            self.phase.publish(IDLE);
        }
        id
    }

    /// What the job ended with; `None` while none has ended.
    #[inline]
    pub(super) fn status(&self) -> Option<i32> {
        // the phase first: only in `DONE` is the cell the UI task's
        if self.phase.phase() != DONE {
            return None;
        }
        // SAFETY: the job ended (`DONE`): the cell is the UI task's
        Some(unsafe { read_volatile(addr_of!((*self.data.get()).status)) })
    }

    /// The next frame the job would read.
    ///
    /// # Safety
    /// No job is in flight (`status` answers).
    #[inline]
    pub(super) unsafe fn cursor(&self) -> u32 {
        read_volatile(addr_of!((*self.data.get()).cursor))
    }

    /// The first `columns` pairs of the result.
    ///
    /// # Safety
    /// No job is in flight (`status` answers), and no job starts while the pairs are read.
    #[inline]
    pub(super) unsafe fn pairs(&self, columns: u32) -> &[[i16; 2]] {
        core::slice::from_raw_parts(
            addr_of!((*self.data.get()).result).cast::<[i16; 2]>(),
            columns as usize,
        )
    }

    /// The job ended (the runtime calls the job-end entry in the UI task): the status is kept and the UI task owns the cell again. The file's entry then posts
    /// `PoolEvent::PeakDone` to the owner (`Owner::post`), so the window changes under the owner's guard.
    ///
    /// # Safety
    /// `ctx` is the pointer the job was posted with (a `PeakJob`).
    pub unsafe fn end(ctx: *mut u8, status: i32) {
        let job = &*(ctx as *const PeakJob);
        // the job ended, so the worker does not touch the data any more
        write_volatile(addr_of_mut!((*job.data.get()).status), status);
        job.phase.publish(DONE);
    }
}

/// The job's cell: a static of the service file, never a field of the owner.
pub struct PeakJobs {
    pub(super) job: PeakJob,
}

impl PeakJobs {
    pub const fn new() -> PeakJobs {
        PeakJobs {
            job: PeakJob::new(),
        }
    }
}

impl Default for PeakJobs {
    fn default() -> Self {
        Self::new()
    }
}

/// The most steps in a row that may find the store busy before the job ends with `E_BUSY` (the window is then `Failed` and the next ask for it starts a new job). A store lock is held for one
/// run at a time, so a lock that stays held for this many steps is not a load or a read that will finish soon; without the bound the job would retry for ever.
pub(crate) const BUSY_STEPS_MAX: u32 = 1000;

/// Worker task. Calls the window source for one chunk and returns its value (1: more). It touches only the cell, and only while the phase is Posted or Running.
unsafe extern "C" fn step(ctx: *mut u8) -> i32 {
    let job = &*(ctx as *const PeakJob);
    match job.phase.phase() {
        POSTED => job.phase.publish(RUNNING),
        RUNNING => {}
        _ => return E_CONTRACT,
    }
    let d = job.data.get();
    let status = match read_volatile(addr_of!((*d).source)) {
        Some(source) => source.step(
            addr_of!((*d).handle),
            addr_of!((*d).path) as *const u8,
            Cut {
                first: (*d).key.first,
                frames: (*d).key.frames,
                columns: (*d).key.columns,
                width: (*d).key.width,
                stamp: read_volatile(addr_of!((*d).stamp)),
            },
            addr_of_mut!((*d).result) as *mut i16,
            addr_of_mut!((*d).cursor),
            addr_of_mut!((*d).run),
        ),
        None => E_CONTRACT,
    };
    // a busy store is no failure for a while: the next step tries again, up to `BUSY_STEPS_MAX` in a row
    let busy = addr_of_mut!((*d).busy);
    if status == E_BUSY {
        *busy += 1;
        return if *busy > BUSY_STEPS_MAX { E_BUSY } else { 1 };
    }
    *busy = 0;
    status
}

#[cfg(test)]
mod tests;
