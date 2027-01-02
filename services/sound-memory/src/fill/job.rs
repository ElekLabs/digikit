//! `FillJob`: the one fill on the worker task. Its data is not in the memory owner: the worker reads the order and writes the buffers
//! while the UI task may be inside the owner, so it is a static of its user, and a phase word hands it between the tasks:
//!
//! ```text
//! Idle --post (UI)--> Posted (worker: the step) --end of the job (UI)--> Done --take (UI)--> Idle
//! ```
use super::sender::{send_pages, Buffers};
use crate::failed::Failed;
use crate::link::Link;
use crate::pages::Extent;
use crate::source::Source;
use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::ptr::{read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::handoff::Handoff;

const IDLE: u32 = 0;
const POSTED: u32 = 1;
const DONE: u32 = 2;

/// What one job sends: the bytes of `source`, to the region that holds the pages `run`.
#[derive(Clone, Copy)]
pub struct Order<S> {
    pub source: S,
    pub run: Extent,
}

/// All of it starts as zero bytes, so the static is `.bss` and adds nothing to the service file: `order` and `result` are written before
/// the phase that lets them be read.
struct Data<L, S> {
    link: Option<L>,
    order: MaybeUninit<Order<S>>,
    result: MaybeUninit<Result<(), Failed>>,
    buffers: Buffers,
}

pub struct FillJob<L, S> {
    phase: Handoff,
    /// Set by the UI task, read by the job between pages.
    cancelled: UnsafeCell<bool>,
    data: UnsafeCell<Data<L, S>>,
}

// The phase word hands the data between the tasks (see the module doc); `cancelled` is one byte, written by one side.
unsafe impl<L, S> Sync for FillJob<L, S> {}

impl<L: Link, S: Source> Default for FillJob<L, S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<L: Link, S: Source> FillJob<L, S> {
    pub const fn new() -> Self {
        FillJob {
            phase: Handoff::new(),
            cancelled: UnsafeCell::new(false),
            data: UnsafeCell::new(Data {
                link: None,
                order: MaybeUninit::uninit(),
                result: MaybeUninit::uninit(),
                buffers: Buffers::new(),
            }),
        }
    }

    /// Give the job its DSP end. Call once, before the first `post`.
    pub fn connect(&self, link: L) {
        if self.phase.phase() != POSTED {
            // SAFETY: no job is in flight: the data is the UI task's
            unsafe { (*self.data.get()).link = Some(link) };
        }
    }

    pub(crate) fn idle(&self) -> bool {
        self.phase.phase() == IDLE
    }

    /// Hand `order` to the worker task; `false` when a job is in flight or the core takes no job.
    pub(crate) fn post<C: CoreApi>(&'static self, core: &C, order: Order<S>) -> bool {
        if !self.idle() {
            return false;
        }
        // SAFETY: in `Idle` the data is the UI task's; the publish below releases these writes to the worker
        unsafe {
            (*self.data.get()).order.write(order);
            write_volatile(self.cancelled.get(), false);
        }
        self.phase.publish(POSTED);
        let ctx = self as *const Self as *mut u8;
        // SAFETY: the core's job call; the cell is a static that outlives the job
        let id = unsafe { core.job_post(0, Some(Self::step), Some(Self::end), ctx) };
        if id <= 0 {
            self.phase.publish(IDLE);
        }
        id > 0
    }

    /// Nobody waits for the fill any more: the job ends after the page in flight.
    pub(crate) fn cancel(&self) {
        // SAFETY: one aligned byte, written by the UI task only
        unsafe { write_volatile(self.cancelled.get(), true) }
    }

    /// The result of a job that ended, once; the job is idle again.
    pub(crate) fn take(&self) -> Option<Result<(), Failed>> {
        if self.phase.phase() != DONE {
            return None;
        }
        // SAFETY: the job ended: the data is the UI task's
        let result = unsafe { (*self.data.get()).result.assume_init() };
        self.phase.publish(IDLE);
        Some(result)
    }

    /// The worker task's step: the whole fill.
    unsafe extern "C" fn step(ctx: *mut u8) -> i32 {
        let job = &*ctx.cast::<Self>();
        let data = &mut *job.data.get();
        // SAFETY: `post` wrote the order before the phase that runs this step
        let mut order = data.order.assume_init();
        let Some(link) = data.link.as_mut() else {
            data.result.write(Err(Failed::Read));
            return 0;
        };
        data.result.write(send_pages(
            link,
            &mut order.source,
            order.run,
            &mut data.buffers,
            // SAFETY: one aligned byte
            || unsafe { read_volatile(job.cancelled.get()) },
        ));
        0
    }

    /// The end of the job, in the UI task.
    unsafe extern "C" fn end(ctx: *mut u8, _status: i32) {
        (*ctx.cast::<Self>()).phase.publish(DONE);
    }
}
