//! Peak windows for `sample_pool_peaks_window` and the overviews of the store backing: min/max of `columns` parts of a frame range of a READY pool slot. The PCM is read in the
//! worker task by the backing's window source (`window_source.rs`: the adapter's `dkpool_window_step` or the entry's card file); the UI task only starts, polls and copies. This
//! file owns the rest of a window for every backing: the request, the job, supersede, cancel and the result.
//!
//! One request at a time, for all clients: only one page is on screen, so there is one request and one job cell. A request is a key (client, slot index, token,
//! first frame, frame count, columns, column width). A window has `width` 0 (equal parts); an overview (the entry's 512 bins, `width` frames each, counted from the card file when
//! the client's overview is not the entry's) is the same job over the whole entry, and its result goes to the client's overview, not to a caller. The job (`Job`, in the owner, UI
//! task only) is pending or not; while it is pending, `cur` is what it runs for and `next` holds a newer request when `has_next`.
//!
//! How a job ended is kept apart from its cell, for each kind, so that a page that asks again gets the answer and starts nothing:
//! - the columns or the error of the last window (`window_result.rs`), until another window is asked;
//! - the error of an overview that could not be counted (`overview_failure.rs`), until another overview fails; its entry's next load has another key.
//!
//! `E_BUSY` (the store stayed busy for `BUSY_STEPS_MAX` steps) is kept for neither and is no answer: the next ask starts a new job.
//! A newer window request (of any client) cancels the running window. An overview is bounded and never cancelled by a request: the newer request waits in `next` and starts when it ends.
//!
//! The job and its data cell are in `peak_job.rs`, what a call asks for in `window_ask.rs`, the kept answers in `window_result.rs` and `overview_failure.rs` and what the service file gives at its start in `job_link.rs`.
pub mod job_link;
mod overview_failure;
mod peak_job;
pub mod window_ask;
mod window_result;

use crate::pool::answer::Answer;
use crate::pool::entry::Entry;
use crate::pool::store_pool::{Counted, BINS};
use crate::pool::window_source::WindowSource;
use crate::pool::window_target::Target;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::{CoreApi, JOB_E_CANCELLED};
use dkrt_sdk::{logk, E_BUSY};
use job_link::JobLink;
use overview_failure::OverviewFailure;
#[cfg(test)]
pub(crate) use peak_job::BUSY_STEPS_MAX;
use peak_job::{Key, WindowRequest, KEY0, WINDOW_REQUEST0};
pub use peak_job::{PeakJob, PeakJobs};
use window_ask::WindowAsk;
use window_result::WindowResult;

/// The one job of the owner: what it runs for and what waits (UI task only). The job's data is in the [`PeakJob`].
pub(crate) struct Job {
    pending: bool,
    job: u32,
    cur: Key,
    next: WindowRequest,
    has_next: bool,
    /// The client went away while the job was pending: its end is nobody's.
    abandon: bool,
    /// The running job has been cancelled.
    cancelled: bool,
}

const JOB0: Job = Job {
    pending: false,
    job: 0,
    cur: KEY0,
    next: WINDOW_REQUEST0,
    has_next: false,
    abandon: false,
    cancelled: false,
};

/// The peak windows of the owner and the file's side of their jobs.
pub(crate) struct PeakWindows {
    job: Job,
    link: JobLink,
    window: WindowResult,
    overview_failed: OverviewFailure,
    /// A job ended with an answer a page may wait for, and no tick has taken that yet (`take_answered`).
    answered: bool,
}

// ---- state machine ----------------------------------------------------------------------------------------------------------------

/// Start the job for `req`. 0, or the error of `job_post` (no job is pending then).
fn start<C: CoreApi>(
    core: &C,
    link: JobLink,
    w: &mut Job,
    req: &WindowRequest,
    source: WindowSource,
) -> i32 {
    w.cur = req.key;
    w.cancelled = false;
    w.abandon = false;
    let id = link.cells().job.start(core, link.done(), req, source);
    if id > 0 {
        w.pending = true;
        w.job = id as u32;
        0
    } else {
        w.pending = false;
        id
    }
}

/// Stop the running job, once.
fn cancel<C: CoreApi>(core: &C, w: &mut Job) {
    if !w.cancelled {
        // SAFETY: the core's job call
        unsafe { core.job_cancel(0, w.job) };
        w.cancelled = true;
    }
}

/// Ask for the job of `req`, whose answer is not kept: 0 while it is pending, or the error of `job_post`.
fn request<C: CoreApi>(
    core: &C,
    link: JobLink,
    w: &mut Job,
    req: &WindowRequest,
    source: WindowSource,
) -> i32 {
    let key = req.key;
    if w.pending {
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
    start(core, link, w, req, source)
}

/// The client's module went away: stop its job.
fn reset_job<C: CoreApi>(core: &C, w: &mut Job, client: u32) {
    if w.has_next && w.next.key.client == client {
        w.has_next = false;
    }
    if w.pending && w.cur.client == client {
        cancel(core, w);
        w.abandon = true;
    }
}

/// The request of `key` for the entry of `target`.
fn request_of(target: &Target, key: Key) -> WindowRequest {
    let mut req = WINDOW_REQUEST0;
    req.key = key;
    req.handle = target.handle;
    req.path = target.path;
    req.stamp = target.stamp;
    req
}

impl PeakWindows {
    pub(crate) const fn new(link: JobLink) -> PeakWindows {
        PeakWindows {
            job: JOB0,
            link,
            window: WindowResult::new(),
            overview_failed: OverviewFailure::new(),
            answered: false,
        }
    }

    /// Make the windows in `slot` (the initial state is not all-zero bytes: each field is written one by one).
    pub(crate) fn init(slot: &mut MaybeUninit<PeakWindows>, link: JobLink) {
        let p = slot.as_mut_ptr();
        // SAFETY: `p` is the slot; each field is written whole, without reading the old bytes.
        unsafe {
            addr_of_mut!((*p).job).write(JOB0);
            addr_of_mut!((*p).link).write(link);
            WindowResult::init(addr_of_mut!((*p).window));
            addr_of_mut!((*p).overview_failed).write(OverviewFailure::new());
            addr_of_mut!((*p).answered).write(false);
        }
    }

    /// Did a job end with an answer since the last call? A window or an overview that was counted or failed is one. A job that a newer window replaced or whose client left answers
    /// nobody, and neither does a busy store: a page drawn for it would start the job again at once.
    pub(crate) fn take_answered(&mut self) -> bool {
        core::mem::take(&mut self.answered)
    }

    /// Client teardown (`Samples::release`).
    pub(crate) fn reset<C: CoreApi>(&mut self, core: &C, client: usize) {
        let client = client as u32;
        reset_job(core, &mut self.job, client);
        self.window.forget_client(client);
        self.overview_failed.forget_client(client);
    }

    #[cfg(test)]
    pub(crate) fn keeps_an_overview_failure(&self) -> bool {
        self.overview_failed.is_kept()
    }

    /// The end of a job (the `PeakDone` event, applied after the call it arrived in): keep its answer (a window's columns or error, an overview's error; a counted overview is given to
    /// `deliver`, the client's overview), then start the request that waits in `next`.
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
        let Some(status) = cell.status() else {
            return;
        };
        let w = &mut self.job;
        if !w.pending {
            return;
        }
        let key = w.cur;
        if status != 0 && status != JOB_E_CANCELLED {
            // SAFETY: the job ended; the log call of the core
            unsafe {
                let cursor = cell.cursor();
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
        // a window that a newer one replaces answers nobody (an overview that waits does not replace it)
        let replaced = key.is_window() && w.has_next && w.next.key.is_window();
        if live && !replaced && status != JOB_E_CANCELLED && status != E_BUSY {
            // SAFETY: the job ended, and the next one starts after the pairs are copied
            let pairs: &[[i16; 2]] = if status == 0 {
                unsafe { cell.pairs(key.columns) }
            } else {
                &[]
            };
            if key.is_window() {
                self.window.keep(key, status, pairs);
            } else if status == 0 {
                deliver(Counted {
                    client: key.client as usize,
                    index: key.index,
                    token: key.token,
                    frames: key.frames,
                    width: key.width,
                    pairs,
                });
            } else {
                self.overview_failed.keep(key, status);
            }
            self.answered = true;
        }
        w.pending = false;
        w.abandon = false;
        if w.has_next {
            w.has_next = false;
            let req = w.next;
            if let Some(source) = source {
                start(core, link, w, &req, source);
            }
            // a waiting request that could not start: its page must ask again to hear why
            self.answered |= !w.pending;
        }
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
        if let Some(rc) = unsafe { self.window.answer(&key, answer) } {
            return rc;
        }
        self.window.keep_only(&key);
        let req = request_of(&target, key);
        request(core, self.link, &mut self.job, &req, target.source)
    }

    /// Ask for the overview of `entry`, which `target` is (a store backing's, when the client's overview is another entry's): the same job over the whole entry in columns of equal
    /// width. The caller answers "not ready" until the overview is in; the call is repeated while it is not. The answer is the error of an overview that could not be counted: it
    /// starts no job again.
    pub(crate) fn overview<C: CoreApi>(
        &mut self,
        core: &C,
        target: Target,
        entry: Entry,
    ) -> Option<i32> {
        let frames = target.handle.frames;
        if frames == 0 {
            return None;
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
        if let Some(error) = self.overview_failed.of(&key) {
            return Some(error);
        }
        let req = request_of(&target, key);
        // a job that cannot be posted is "not ready" like a pending one: the next draw asks again
        request(core, self.link, &mut self.job, &req, target.source);
        None
    }
}

#[cfg(test)]
mod tests;
