//! `TransferJob`: the one load on the worker task. Its data is not in the pool: the worker reads the order and writes the buffers and the
//! overview while the UI task may be inside the pool, so it is a static of the service file, and a phase word hands it between the tasks:
//!
//! ```text
//! Idle --post (UI)--> Posted (worker: the step) --end of the job (UI)--> Done --take (UI)--> Idle
//! ```
//!
//! The overview of a block is written by the job while that block loads, and read by the UI task only once the block is ready.
use super::allocator::{Layout, BLOCKS};
use super::overview::Overview;
use super::transfer::{send_sample, Buffers, Dsp, Failed, Source};
use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::ptr::{read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::handoff::Handoff;
use dkrt_abi::store_reader::FileRef;

const IDLE: u32 = 0;
const POSTED: u32 = 1;
const DONE: u32 = 2;

/// What one job sends.
#[derive(Clone, Copy)]
pub struct Order {
    pub file: FileRef,
    pub layout: Layout,
    pub block: usize,
}

struct CardFile(FileRef);

impl Source for CardFile {
    fn read(&mut self, sector: u32, out: &mut [u8]) -> bool {
        self.0.read_into(sector, out).is_ok()
    }
}

/// All of it starts as zero bytes, so the static is `.bss` and adds nothing to the service file: `order` and `result` are written before
/// the phase that lets them be read.
struct Data<D> {
    dsp: Option<D>,
    order: MaybeUninit<Order>,
    result: MaybeUninit<Result<(), Failed>>,
    buffers: Buffers,
}

pub struct TransferJob<D> {
    phase: Handoff,
    /// Set by the UI task, read by the job between pages.
    cancelled: UnsafeCell<bool>,
    data: UnsafeCell<Data<D>>,
    overviews: UnsafeCell<[Overview; BLOCKS]>,
}

// The phase word hands the data between the tasks (see the module doc); `cancelled` is one byte, written by one side.
unsafe impl<D> Sync for TransferJob<D> {}

impl<D: Dsp> Default for TransferJob<D> {
    fn default() -> Self {
        Self::new()
    }
}

impl<D: Dsp> TransferJob<D> {
    pub const fn new() -> Self {
        TransferJob {
            phase: Handoff::new(),
            cancelled: UnsafeCell::new(false),
            data: UnsafeCell::new(Data {
                dsp: None,
                order: MaybeUninit::uninit(),
                result: MaybeUninit::uninit(),
                buffers: Buffers::new(),
            }),
            overviews: UnsafeCell::new([const { Overview::new() }; BLOCKS]),
        }
    }

    /// Give the job its DSP end. Call once, before the first `post`.
    pub fn connect(&self, dsp: D) {
        if self.phase.phase() != POSTED {
            // SAFETY: no job is in flight: the data is the UI task's
            unsafe { (*self.data.get()).dsp = Some(dsp) };
        }
    }

    pub fn idle(&self) -> bool {
        self.phase.phase() == IDLE
    }

    /// Hand `order` to the worker task; `false` when a job is in flight or the core takes no job.
    pub fn post<C: CoreApi>(&'static self, core: &C, order: Order) -> bool {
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

    /// Nobody waits for the load any more: the job ends after the page in flight.
    pub fn cancel(&self) {
        // SAFETY: one aligned byte, written by the UI task only
        unsafe { write_volatile(self.cancelled.get(), true) }
    }

    /// The result of a job that ended, once; the job is idle again.
    pub fn take(&self) -> Option<Result<(), Failed>> {
        if self.phase.phase() != DONE {
            return None;
        }
        // SAFETY: the job ended: the data is the UI task's
        let result = unsafe { (*self.data.get()).result.assume_init() };
        self.phase.publish(IDLE);
        Some(result)
    }

    /// The overview of a ready block.
    ///
    /// # Safety
    /// Block `block` is ready (no job writes its overview).
    pub unsafe fn overview(&self, block: usize) -> &Overview {
        &*self.overviews.get().cast::<Overview>().add(block)
    }

    /// The worker task's step: the whole load.
    unsafe extern "C" fn step(ctx: *mut u8) -> i32 {
        let job = &*ctx.cast::<Self>();
        let data = &mut *job.data.get();
        // SAFETY: `post` wrote the order before the phase that runs this step
        let order = data.order.assume_init();
        let Some(dsp) = data.dsp.as_mut() else {
            data.result.write(Err(Failed::Read));
            return 0;
        };
        let overview = &mut *job.overviews.get().cast::<Overview>().add(order.block);
        data.result.write(send_sample(
            dsp,
            &mut CardFile(order.file),
            order.layout,
            &mut data.buffers,
            overview,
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
