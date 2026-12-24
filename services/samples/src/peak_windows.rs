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
//! The job and its data cell are in `peak_job.rs`, what a call asks for in `window_ask.rs` and what the service file gives at its start in `job_link.rs`.
pub mod job_link;
mod peak_job;
pub mod window_ask;

use crate::pool::answer::Answer;
use crate::pool::entry::Entry;
use crate::pool::store_pool::{Counted, BINS};
use crate::pool::window_source::WindowSource;
use crate::pool::window_target::Target;
use core::mem::MaybeUninit;
use core::ptr::{addr_of, addr_of_mut, read_volatile};
use dkrt_abi::core_api::{CoreApi, JOB_E_CANCELLED};
use dkrt_sdk::{logk, E_BUSY};
use job_link::JobLink;
use peak_job::{step, Key, WindowRequest, DONE, IDLE, KEY0, POSTED, WINDOW_REQUEST0};
pub use peak_job::{PeakJob, PeakJobs};
use window_ask::WindowAsk;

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
    next: WindowRequest,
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
    next: WINDOW_REQUEST0,
    has_next: false,
    abandon: false,
    cancelled: false,
};

/// The peak window of the owner and the file's side of its jobs.
pub(crate) struct PeakWindows {
    win: Window,
    link: JobLink,
}

// ---- state machine ----------------------------------------------------------------------------------------------------------------

/// Zero the result, set the cursor and post the job for `req`. 0, or the error of `job_post` (the state is Idle then).
fn start<C: CoreApi>(
    core: &C,
    link: JobLink,
    w: &mut Window,
    req: &WindowRequest,
    source: WindowSource,
) -> i32 {
    let cell = &link.cells().job;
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
        (*d).source = Some(source);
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
            Some(link.done()),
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
/// `out` holds the columns of the request (4 bytes each), or there is none (an overview).
unsafe fn lookup<C: CoreApi>(
    core: &C,
    link: JobLink,
    w: &mut Window,
    req: &WindowRequest,
    source: WindowSource,
    out: Option<Answer>,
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
    if let (true, Some(out)) = (w.cur == key, out) {
        if state == State::Ready {
            // in `Done` (or `Idle`) the cell is the UI task's
            out.take(
                addr_of!((*link.cells().job.data.get()).result) as *const u8,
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
    start(core, link, w, req, source)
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
    pub(crate) const fn new(link: JobLink) -> PeakWindows {
        PeakWindows { win: WINDOW0, link }
    }

    /// Make the window in `slot` (the initial state is not all-zero bytes: `State` is written one by one).
    pub(crate) fn init(slot: &mut MaybeUninit<PeakWindows>, link: JobLink) {
        let p = slot.as_mut_ptr();
        // SAFETY: `p` is the slot; each field is written whole, without reading the old bytes.
        unsafe {
            addr_of_mut!((*p).win).write(WINDOW0);
            addr_of_mut!((*p).link).write(link);
        }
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
        source: Option<WindowSource>,
        alive: impl Fn(usize, u32, u32) -> bool,
        deliver: impl FnOnce(Counted<'_>),
    ) {
        let link = self.link;
        let cell = &link.cells().job;
        // the phase first: only in `DONE` is the cell the UI task's
        if cell.phase.phase() != DONE {
            return;
        }
        // SAFETY: the job ended (`DONE`): the cell is the UI task's
        let status = unsafe { read_volatile(addr_of!((*cell.data.get()).status)) };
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
            if let Some(source) = source {
                start(core, link, w, &req, source);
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

    /// `sample_pool_peaks_window`, UI task. `target` is what the backing made of the call (`Backing::window_target`). A call is refused for its entry first (`target`),
    /// then for its arguments and its buffer, then for the range.
    pub(crate) fn window<C: CoreApi>(
        &mut self,
        core: &C,
        target: Result<Target, i32>,
        ask: &WindowAsk,
        answer: Answer,
    ) -> i32 {
        let target = match target {
            Ok(t) => t,
            Err(e) => return e,
        };
        let checked = ask
            .check()
            .and_then(|()| answer.holds_samples(ask.bytes()))
            .and_then(|()| ask.within(target.handle.frames));
        if let Err(e) = checked {
            return e;
        }
        let key = Key {
            client: target.client as u32,
            index: ask.entry().index(),
            token: ask.entry().token(),
            first: ask.first(),
            frames: ask.frames(),
            columns: ask.columns(),
            width: 0,
        };
        // SAFETY: the buffer holds the columns (`holds_samples`)
        unsafe { self.ask(core, target, key, Some(answer)) }
    }

    /// Ask for the overview of `entry`, which `target` is (a store backing's, when the client's overview is another entry's): the same job over the whole entry in columns of equal
    /// width. The caller answers "not ready" until the overview is in; the call is repeated while it is not.
    pub(crate) fn overview<C: CoreApi>(&mut self, core: &C, target: Target, entry: Entry) {
        let frames = target.handle.frames;
        if frames == 0 {
            return;
        }
        let width = frames.div_ceil(BINS as u32);
        let key = Key {
            client: target.client as u32,
            index: entry.index(),
            token: entry.token(),
            first: 0,
            frames,
            columns: frames.div_ceil(width),
            width,
        };
        // SAFETY: an overview copies nothing to the caller
        unsafe { self.ask(core, target, key, None) };
    }

    /// # Safety
    /// `out` is as for `lookup`.
    unsafe fn ask<C: CoreApi>(
        &mut self,
        core: &C,
        target: Target,
        key: Key,
        out: Option<Answer>,
    ) -> i32 {
        let mut req = WINDOW_REQUEST0;
        req.key = key;
        req.handle = target.handle;
        req.path = target.path;
        req.stamp = target.stamp;
        lookup(core, self.link, &mut self.win, &req, target.source, out)
    }
}

#[cfg(test)]
mod tests;
