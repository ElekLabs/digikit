//! Peak windows for `sample_pool_peaks_window` and the overviews of the store backing: min/max of `columns` parts of a frame range of a READY pool slot. The PCM is read in the
//! worker task by the backing's window source (`window_source.rs`: the adapter's `dkpool_window_step` or the entry's card file); the UI task only starts, polls and copies. This
//! file owns the rest of a window for every backing: the request, the job, supersede, cancel and the result.
//!
//! One request at a time, for all clients: only one page is on screen, so there is one request, one job cell and one result. A request is a key (client, slot index, token,
//! first frame, frame count, columns, column width). A window has `width` 0 (equal parts); an overview (the entry's 512 bins, `width` frames each, counted from the card file when
//! the client's overview is not the entry's) is the same job over the whole entry, and its result goes to the client's overview, not to a caller. States (`Window`, in the owner, UI task only):
//!   Idle    nothing requested, or the last result is not valid any more
//!   Pending a job runs for `cur`; `next` holds a newer request when `has_next`
//!   Ready   the job's cell holds the pairs of `cur` (a window)
//!   Failed  the job of a window ended with an error; it is returned until the key changes (no retry), except `E_BUSY` (the store stayed busy for `BUSY_STEPS_MAX` steps): the next ask starts a new job
//! A newer window request (of any client) cancels the running window. An overview is bounded and never cancelled by a request: the newer request waits in `next` and starts when it ends.
//!
//! The job's data is not in the owner. The worker task reads the request and writes the result and the cursor while the UI task may be inside the owner, so the data of a job is a
//! [`PeakJob`], one cell in [`PeakJobs`] (a static of the service file), and one phase word hands it between the tasks:
//!
//! ```text
//! Idle --start (UI)--> Posted --first step (worker)--> Running --end of the job (UI)--> Done --start (UI)--> Posted ...
//! ```
//!
//! The UI task touches a cell only in `Idle` and `Done`, the worker task only in `Posted` and `Running`; each phase is one aligned word store through a [`Handoff`] (a volatile `u32` with a release fence before the store and an acquire fence after a read). A new key while a
//! job runs goes to `next`; the old job is cancelled and, when its end arrives as a `PeakDone` event (`Samples::peak_done`), the job for `next` starts. So there are never two jobs.
use crate::events::PoolEvent;
use crate::store_pool::{Cut, BINS};
use crate::window_source::WindowSource;
use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::core_api::{CoreApi, JOB_E_CANCELLED};
use dkrt_abi::handoff::Handoff;
use dkrt_abi::store_reader::Run;
use dkrt_sdk::api::JobDoneFn;
use dkrt_sdk::sample_tracks::{Handle, PATH};
use dkrt_sdk::{logk, E_BUSY, E_CONTRACT, E_RANGE};

pub const WINDOW_MAX: usize = 128;

/// Most columns of one job: the bins of an overview.
const COLUMNS_MAX: usize = BINS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Key {
    client: u32,
    index: u32,
    token: u32,
    first: u32,
    frames: u32,
    columns: u32,
    /// 0: a window (`columns` equal parts); else the frames of one column (an overview).
    width: u32,
}

impl Key {
    fn is_window(&self) -> bool {
        self.width == 0
    }
}

/// A request: the key, a copy of the backing handle, the NUL-terminated path the adapter gets and the content hash of the file the entry was loaded from.
#[derive(Clone, Copy)]
pub(crate) struct Req {
    key: Key,
    handle: Handle,
    path: [u8; PATH + 1],
    stamp: u32,
}

const KEY0: Key = Key {
    client: 0,
    index: 0,
    token: 0,
    first: 0,
    frames: 0,
    columns: 0,
    width: 0,
};

const REQ0: Req = Req {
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Idle,
    Pending,
    Ready,
    Failed(i32),
}

/// The one window of the owner: its state machine (UI task only). The job's data is in the [`PeakJob`].
pub(crate) struct Window {
    state: State,
    job: u32,
    cur: Key,
    next: Req,
    has_next: bool,
    /// The client went away while Pending: the end of the job ends in Idle.
    abandon: bool,
    /// The running job has been cancelled.
    cancelled: bool,
}

const WINDOW0: Window = Window {
    state: State::Idle,
    job: 0,
    cur: KEY0,
    next: REQ0,
    has_next: false,
    abandon: false,
    cancelled: false,
};

/// The peak window of the owner.
pub(crate) struct PeakWindows {
    win: Window,
}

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
    /// The job-end entry, kept for the job that follows this one on the same window.
    done: Option<JobDoneFn>,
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
                handle: REQ0.handle,
                path: [0; PATH + 1],
                stamp: 0,
                source: None,
                done: None,
                result: [0; 2 * COLUMNS_MAX],
                run: Run::zeroed(),
                cursor: 0,
                status: 0,
                busy: 0,
            }),
        }
    }

    /// The job ended (the runtime calls the job-end entry in the UI task): the status is kept, the UI task owns the cell again, and the event that carries the end to the owner is
    /// returned. The file's entry posts it to its cell (`Owner::post`), so the window changes under the owner's guard.
    ///
    /// # Safety
    /// `ctx` is the pointer the job was posted with (a `PeakJob`).
    pub unsafe fn end(ctx: *mut u8, status: i32) -> PoolEvent {
        let job = &*(ctx as *const PeakJob);
        // the job ended, so the worker does not touch the data any more
        write_volatile(addr_of_mut!((*job.data.get()).status), status);
        job.phase.publish(DONE);
        PoolEvent::PeakDone {
            job: job as *const PeakJob,
        }
    }

    /// Test support: the phase.
    #[cfg(test)]
    pub(crate) fn phase_of(&self) -> u32 {
        self.phase.phase()
    }
}

/// The job's cell: a static of the service file, never a field of the owner.
pub struct PeakJobs {
    job: PeakJob,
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

// ---- state machine ----------------------------------------------------------------------------------------------------------------

/// The arguments that need no slot: `out` aligned, `columns` in range, enough capacity, a non-empty range.
fn check_args(out: *const u8, frames: u32, columns: u32, capacity: u32) -> Result<(), i32> {
    if out.is_null()
        || (out as usize & 1) != 0
        || columns < 1
        || columns as usize > WINDOW_MAX
        || capacity < columns * 4
        || frames < 1
    {
        return Err(E_CONTRACT);
    }
    Ok(())
}

/// What `start` needs besides the request: the backing's window source and the job-end entry (the file's: it posts the end to the owner).
#[derive(Clone, Copy)]
pub(crate) struct Link {
    pub(crate) source: WindowSource,
    pub(crate) done: JobDoneFn,
}

/// What a backing resolves a call of a module to: the client, the entry's handle (its frame count is the range the window may take), the NUL-terminated path of its
/// card file, the content hash of that file as the entry was loaded (0 where the source does not check it), and the source that reads it.
pub(crate) struct Target {
    pub(crate) client: usize,
    pub(crate) handle: Handle,
    pub(crate) path: [u8; PATH + 1],
    pub(crate) stamp: u32,
    pub(crate) source: WindowSource,
}

/// Zero the result, set the cursor and post the job for `req`. 0, or the error of `job_post` (the state is Idle then).
fn start<C: CoreApi>(core: &C, cell: &PeakJob, w: &mut Window, req: &Req, link: Link) -> i32 {
    debug_assert!(
        matches!(cell.phase.phase(), IDLE | DONE),
        "a job runs in this cell"
    );
    w.cur = req.key;
    w.cancelled = false;
    w.abandon = false;
    // SAFETY: in `Idle` and `Done` the cell is the UI task's; the phase store below is a release, so the worker sees these writes
    unsafe {
        let d = cell.data.get();
        (*d).key = req.key;
        (*d).handle = req.handle;
        (*d).path = req.path;
        (*d).stamp = req.stamp;
        (*d).source = Some(link.source);
        (*d).done = Some(link.done);
        addr_of_mut!((*d).result)
            .cast::<i16>()
            .write_bytes(0, 2 * req.key.columns as usize);
        (*d).cursor = req.key.first;
        (*d).busy = 0;
    }
    // the worker may run the step as soon as the runtime has the job: the phase goes first
    cell.phase.publish(POSTED);
    // SAFETY: the core's job call; the cell is a static of the file that outlives the job
    let id = unsafe {
        core.job_post(
            0,
            Some(step),
            Some(link.done),
            cell as *const PeakJob as *mut u8,
        )
    };
    if id > 0 {
        w.state = State::Pending;
        w.job = id as u32;
        0
    } else {
        cell.phase.publish(IDLE);
        w.state = State::Idle;
        id
    }
}

/// Stop the running job, once.
fn cancel<C: CoreApi>(core: &C, w: &mut Window) {
    if !w.cancelled {
        // SAFETY: the core's job call
        unsafe { core.job_cancel(0, w.job) };
        w.cancelled = true;
    }
}

/// The key logic of one call with a valid request: the columns when ready (copied to `out`, windows only), 0 while pending, or an error.
///
/// # Safety
/// `out` is writable for the columns of the request (4 bytes each) unless the request is an overview (`out` is not used).
unsafe fn lookup<C: CoreApi>(
    core: &C,
    cell: &PeakJob,
    w: &mut Window,
    req: &Req,
    link: Link,
    out: *mut u8,
) -> i32 {
    let key = req.key;
    let state = w.state;
    if state == State::Pending {
        // the request the job runs for or the one that waits: asked again, it is the same
        if !w.abandon && ((!w.cancelled && key == w.cur) || (w.has_next && key == w.next.key)) {
            return 0;
        }
        // only a window cancels a window: an overview is bounded and the request waits for its end
        if key.is_window() && w.cur.is_window() && !w.abandon {
            cancel(core, w);
        }
        w.next = *req;
        w.has_next = true;
        w.abandon = false;
        return 0;
    }
    if w.cur == key && key.is_window() {
        if state == State::Ready {
            // in `Done` (or `Idle`) the cell is the UI task's
            core::ptr::copy_nonoverlapping(
                addr_of!((*cell.data.get()).result) as *const u8,
                out,
                key.columns as usize * 4,
            );
            return key.columns as i32;
        }
        if let State::Failed(e) = state {
            // a busy store is the one failure that is not about the window: asked again, it starts a new job
            if e != E_BUSY {
                return e;
            }
        }
    }
    start(core, cell, w, req, link)
}

/// The columns of an overview a job counted, for the client's overview.
pub(crate) struct Counted<'a> {
    pub(crate) client: usize,
    pub(crate) index: u32,
    pub(crate) token: u32,
    pub(crate) frames: u32,
    pub(crate) width: u32,
    pub(crate) pairs: &'a [[i16; 2]],
}

/// The client's module went away: stop its job; no result is kept.
fn reset_window<C: CoreApi>(core: &C, w: &mut Window, client: u32) {
    if w.has_next && w.next.key.client == client {
        w.has_next = false;
    }
    if w.state == State::Pending {
        if w.cur.client == client {
            cancel(core, w);
            w.abandon = true;
        }
    } else if w.cur.client == client {
        w.state = State::Idle;
    }
}

impl PeakWindows {
    pub(crate) const fn new() -> PeakWindows {
        PeakWindows { win: WINDOW0 }
    }

    /// Make the window in `slot` (the initial state is not all-zero bytes: `State` is written one by one).
    pub(crate) fn init(slot: &mut MaybeUninit<PeakWindows>) {
        let p = slot.as_mut_ptr();
        // SAFETY: `p` is the slot; the window is written whole, without reading the old bytes.
        unsafe { addr_of_mut!((*p).win).write(WINDOW0) };
    }

    /// Client teardown (`Samples::release`).
    pub(crate) fn reset<C: CoreApi>(&mut self, core: &C, client: usize) {
        reset_window(core, &mut self.win, client as u32);
    }

    /// The end of a job (the `PeakDone` event, applied after the call it arrived in): a newer request waits in `next`: start it. Otherwise take the result: a window keeps it for its
    /// caller, an overview is given to `deliver` (the client's overview).
    ///
    /// `alive(client, index, token)`: does the entry still hold the same load? (Supplied by the backing: a reloaded, cleared or unloaded entry drops the result.)
    pub(crate) fn finish<C: CoreApi>(
        &mut self,
        core: &C,
        alive: impl Fn(usize, u32, u32) -> bool,
        deliver: impl FnOnce(Counted<'_>),
        cell: &PeakJob,
        source: Option<WindowSource>,
    ) {
        // the phase first: only in `DONE` is the cell the UI task's
        if cell.phase.phase() != DONE {
            return;
        }
        // SAFETY: the job ended (`DONE`): the cell is the UI task's
        let (status, done) = unsafe {
            let d = cell.data.get();
            (
                read_volatile(addr_of!((*d).status)),
                read_volatile(addr_of!((*d).done)),
            )
        };
        let w = &mut self.win;
        if w.state != State::Pending {
            return;
        }
        let key = w.cur;
        if status != 0 && status != JOB_E_CANCELLED {
            // SAFETY: the log call of the core; `DONE`: the cell is the UI task's
            unsafe {
                let cursor = read_volatile(addr_of!((*cell.data.get()).cursor));
                core.log(
                    logk::PEAK_JOB,
                    logk::F_ERROR,
                    [
                        u32::from(!key.is_window()),
                        status as u32,
                        key.index,
                        key.columns,
                        cursor,
                    ],
                )
            }
        }
        // the slot may have been loaded again meanwhile: the next call asks again
        let live = !w.abandon && alive(key.client as usize, key.index, key.token);
        // an overview has no state of its own: it goes to the client's overview (also when a newer request waits) or the next call asks again
        if !key.is_window() && status == 0 && live {
            // SAFETY: `DONE`: the cell is the UI task's; the pairs are the first `columns` of the result
            let pairs = unsafe {
                core::slice::from_raw_parts(
                    addr_of!((*cell.data.get()).result).cast::<[i16; 2]>(),
                    key.columns as usize,
                )
            };
            deliver(Counted {
                client: key.client as usize,
                index: key.index,
                token: key.token,
                frames: key.frames,
                width: key.width,
                pairs,
            });
        }
        if w.has_next {
            w.has_next = false;
            let req = w.next;
            if let (Some(source), Some(done)) = (source, done) {
                start(core, cell, w, &req, Link { source, done });
            } else {
                w.state = State::Idle;
            }
            return;
        }
        w.abandon = false;
        w.state = if !key.is_window() || !live {
            State::Idle
        } else if status == 0 {
            State::Ready
        } else if status == JOB_E_CANCELLED {
            State::Idle
        } else {
            State::Failed(status)
        };
    }

    /// `sample_pool_peaks_window`, UI task. `target` is what the backing made of the call (`Backing::window_target`).
    ///
    /// # Safety
    /// `out` is null or writable for `capacity` bytes.
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn window<C: CoreApi>(
        &mut self,
        core: &C,
        jobs: &PeakJobs,
        done: JobDoneFn,
        target: Result<Target, i32>,
        index: u32,
        token: u32,
        first: u32,
        frames: u32,
        columns: u32,
        out: *mut u8,
        capacity: u32,
    ) -> i32 {
        let target = match target {
            Ok(t) => t,
            Err(e) => return e,
        };
        if let Err(e) = check_args(out, frames, columns, capacity) {
            return e;
        }
        if first as u64 + frames as u64 > target.handle.frames as u64 {
            return E_RANGE;
        }
        let key = Key {
            client: target.client as u32,
            index,
            token,
            first,
            frames,
            columns,
            width: 0,
        };
        self.ask(core, jobs, done, target, key, out)
    }

    /// Ask for the overview of the entry of `target` (a store backing's, when the client's overview is another entry's): the same job over the whole entry in columns of equal
    /// width. The caller answers "not ready" until the overview is in; the call is repeated while it is not.
    pub(crate) fn overview<C: CoreApi>(
        &mut self,
        core: &C,
        jobs: &PeakJobs,
        done: JobDoneFn,
        target: Target,
        index: u32,
        token: u32,
    ) {
        let frames = target.handle.frames;
        if frames == 0 {
            return;
        }
        let width = frames.div_ceil(BINS as u32);
        let key = Key {
            client: target.client as u32,
            index,
            token,
            first: 0,
            frames,
            columns: frames.div_ceil(width),
            width,
        };
        // SAFETY: an overview copies nothing to the caller
        unsafe { self.ask(core, jobs, done, target, key, core::ptr::null_mut()) };
    }

    /// # Safety
    /// `out` is as for `lookup`.
    unsafe fn ask<C: CoreApi>(
        &mut self,
        core: &C,
        jobs: &PeakJobs,
        done: JobDoneFn,
        target: Target,
        key: Key,
        out: *mut u8,
    ) -> i32 {
        let mut req = REQ0;
        req.key = key;
        req.handle = target.handle;
        req.path = target.path;
        req.stamp = target.stamp;
        let link = Link {
            source: target.source,
            done,
        };
        lookup(core, &jobs.job, &mut self.win, &req, link, out)
    }

    /// Test support: put the window of `client` in the Pending state as a started job would.
    #[cfg(test)]
    pub(crate) fn set_pending(&mut self, client: usize) {
        self.win.cur.client = client as u32;
        self.win.state = State::Pending;
    }

    /// Test support: was the pending window of `client` stopped by a reset?
    #[cfg(test)]
    pub(crate) fn abandoned(&self, _client: usize) -> bool {
        self.win.abandon
    }
}

#[cfg(test)]
mod tests;
