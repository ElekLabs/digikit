//! Background job queue. The flight of the queue runs on one executor task per device (`executor.rs`): the stock loader worker where the
//! port declares it, else the runtime's I/O task. The contract below is the same on both. A module posts a job with `job_post`: a step function, a done function
//! and a context. The queue holds no knowledge of what a job does.
//!
//! Step contract: `step(ctx)` returns `JOB_MORE` to be called again, 0 when finished, or a negative error. `done(ctx, status)`
//! is called exactly once in the UI task with the final status, or `JOB_E_CANCELLED` after a cancel. A module that is being
//! unloaded gets no `done` (see `retire`).
//!
//! Task rules: `step` runs in the worker task. It computes on its own memory and calls no import. `done` runs in the
//! UI task and may call the API.
//!
//! One job is in flight at a time and the executor runs steps of it only for `BUDGET_BLOCKS` per turn (about 10 ms; without the block clock one step).
//! On the stock worker the flight then ends and the job goes to the end of the queue at the next UI pass (round robin between jobs). On the I/O task the flight
//! stays where it is: the task runs it again after every other runnable I/O job has had a step (the project store's jobs, one I/O slot of eight is the flight's), so
//! a long job never holds back a save by more than one budget, and it needs no UI pass to go on while nobody else waits. The stock worker is shared with the stock
//! sample loads and keeps one budget per submit.
//!
//! Values `JOB_MORE` and `JOB_E_CANCELLED` must match sdk/include/dk/platform/job.h.
mod executor;
use crate::module_call::ModuleCall;
use crate::platform::PLATFORM;
use core::cell::Cell;
use core::ffi::c_void;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{compiler_fence, Ordering};
use dkrt_abi::dev_addr::DevAddr;
#[cfg(not(test))]
use dkrt_abi::platform::SamplePool;
use dkrt_abi::ui_task::UiTask;
use dkrt_sdk::api::{JobDoneFn, JobStepFn};
use dkrt_sdk::*;
use executor::{Executor, Submit};

pub const JOB_MORE: i32 = 1;
pub use dkrt_abi::core_api::JOB_E_CANCELLED;

/// The DT2 sample pool can have 16 requests queued at once (SP_REQS), plus module jobs.
const JOBS: usize = 24;
/// Time one submit may use: about 10 ms of the 1500 Hz block clock.
const BUDGET_BLOCKS: u32 = 15;

const FREE: u8 = 0;
const QUEUED: u8 = 1;
const RUNNING: u8 = 2;

#[derive(Clone, Copy)]
struct Job {
    id: u32,
    /// Source index of the posting module (record index + 1); 0: the runtime or an adapter.
    owner: u8,
    step: Option<JobStepFn>,
    done: Option<JobDoneFn>,
    ctx: *mut u8,
    state: u8,
    cancelled: bool,
    /// The owner is being unloaded: free the entry without calling `done`.
    quiet: bool,
    /// Queue order: the lowest `seq` among the queued jobs goes first.
    seq: u32,
}

const EMPTY: Job = Job {
    id: 0,
    owner: 0,
    step: None,
    done: None,
    ctx: core::ptr::null_mut(),
    state: FREE,
    cancelled: false,
    quiet: false,
    seq: 0,
};

/// UI-task state (changed under an interrupt mask; the worker never reads it).
static mut TABLE: [Job; JOBS] = [EMPTY; JOBS];
static mut NEXT_ID: u32 = 0;
static mut NEXT_SEQ: u32 = 0;

// The flight: the job on the firmware worker. The UI task writes STEP/CTX/IDX/CANCEL, then STATE = FLIGHT_RUN last. The worker
// writes RESULT, then STATE = FLIGHT_END last. The UI task sets STATE = FLIGHT_NONE after it has read RESULT. Every access is
// volatile; each word is written by one task at a time, so no compare-and-swap is needed.
const FLIGHT_NONE: u32 = 0;
const FLIGHT_RUN: u32 = 1;
const FLIGHT_END: u32 = 2;
static mut FLIGHT_STATE: u32 = FLIGHT_NONE;
static mut FLIGHT_STEP: Option<JobStepFn> = None;
static mut FLIGHT_CTX: *mut u8 = core::ptr::null_mut();
static mut FLIGHT_IDX: usize = 0;
static mut FLIGHT_CANCEL: u32 = 0;
static mut FLIGHT_RESULT: i32 = 0;

// The std::function objects for the firmware queue (the same layout the sample adapters use): job = storage[2], manager, invoker;
// done = an empty function (8 zero words).
static mut FN: [u32; 4] = [0; 4];
static mut DONE: [u32; 8] = [0; 8];

unsafe fn locked<T>(f: impl FnOnce() -> T) -> T {
    let sr = crate::platform::irq_mask();
    let result = f();
    crate::platform::irq_restore(sr);
    result
}

/// The std::function manager: copy word 0 for a copy or move, nothing else.
extern "C" fn manager(dest: *mut u32, src: *const u32, op: i32) -> i32 {
    unsafe {
        if op == 1 || op == 2 {
            write_volatile(dest, read_volatile(src));
        }
    }
    0
}

/// The std::function invoker, in the worker task.
extern "C" fn invoker(_storage: *const u8) {
    unsafe { run_flight() }
}

/// Run steps of the flight job while it asks for more, is not cancelled and the budget lasts. The last step's result.
unsafe fn fly() -> i32 {
    let step = read_volatile(addr_of!(FLIGHT_STEP));
    let ctx = read_volatile(addr_of!(FLIGHT_CTX));
    let start = crate::platform::fw_blocks();
    let mut result = JOB_E_CANCELLED;
    if let Some(step) = step {
        loop {
            result = step(ctx);
            if result != JOB_MORE || read_volatile(addr_of!(FLIGHT_CANCEL)) != 0 {
                break;
            }
            let spent = dkrt_abi::platform::blocks_since(&PLATFORM, start)
                .map_or(true, |d| d >= BUDGET_BLOCKS);
            if spent {
                break;
            }
        }
    }
    result
}

/// Publish the last result of the flight: the UI pass collects it.
unsafe fn land(result: i32) {
    write_volatile(addr_of_mut!(FLIGHT_RESULT), result);
    compiler_fence(Ordering::SeqCst);
    write_volatile(addr_of_mut!(FLIGHT_STATE), FLIGHT_END);
}

/// One flight on the stock worker: a budget of steps, then the result goes to the UI pass, which submits the job again when it asks for more.
unsafe fn run_flight() {
    land(fly());
}

/// The executor of this device, chosen on the first submit from the port declaration (`Executor::choose`).
static EXECUTOR: UiTask<Cell<Executor>> = UiTask::new(Cell::new(Executor::Unset));
/// The unavailable-executor event was logged (once per boot).
static UNAVAILABLE_LOGGED: UiTask<Cell<bool>> = UiTask::new(Cell::new(false));

unsafe fn executor() -> Executor {
    if EXECUTOR.get().get() == Executor::Unset {
        EXECUTOR.get().set(Executor::choose(stock_declared()));
    }
    EXECUTOR.get().get()
}

#[cfg(not(test))]
unsafe fn stock_declared() -> bool {
    PLATFORM.worker_declared()
}
#[cfg(test)]
unsafe fn stock_declared() -> bool {
    TEST_STOCK_DECLARED.get().get()
}

/// Queue the flight on the executor.
unsafe fn submit() -> Submit {
    match executor() {
        Executor::Stock => stock_submit(),
        _ => io_submit(),
    }
}

/// Is a job of the queue waiting for its turn? (A flight on the I/O task hands the turn back to the UI pass when it is, so the queue stays round robin.)
unsafe fn others_queued() -> bool {
    locked(|| {
        let mut i = 0;
        while i < JOBS {
            if TABLE[i].state == QUEUED {
                return true;
            }
            i += 1;
        }
        false
    })
}

/// The I/O task's step: run one budget of the flight. A job that asks for more, with no other job of the queue waiting, is not handed back to the UI pass: the step
/// asks the task to run it again (`IO_MORE`), and the task gives the turn to every other runnable I/O job first (round robin, the project store's jobs), so a save
/// waits for one budget at most and a flight with no company goes on at once, with no UI pass between two budgets. With another queued job, or when the job ends or
/// is cancelled, the result goes to the UI pass, which requeues the job at the end and submits the oldest (the queue is round robin as on the stock worker). A cancel
/// that arrives between two budgets costs one more step, as a flight cancelled before it starts runs one on the stock worker.
unsafe extern "C" fn io_flight(_ctx: *mut u8) -> i32 {
    let result = fly();
    if result == JOB_MORE && read_volatile(addr_of!(FLIGHT_CANCEL)) == 0 && !others_queued() {
        return crate::io::IO_MORE;
    }
    land(result);
    0
}

/// Queue the flight on the runtime's I/O task. FLIGHT_STATE is set before the post and put back when the post fails.
unsafe fn io_submit() -> Submit {
    write_volatile(addr_of_mut!(FLIGHT_STATE), FLIGHT_RUN);
    compiler_fence(Ordering::SeqCst);
    let id = crate::io::post(0, Some(io_flight), None, core::ptr::null_mut());
    if id > 0 {
        return Submit::Queued;
    }
    write_volatile(addr_of_mut!(FLIGHT_STATE), FLIGHT_NONE);
    // E_BUSY: all slots in use, or the task is being created by another poster: ask again. Anything else: the kernel refused the task.
    if id == E_BUSY {
        Submit::Busy
    } else {
        Submit::Unavailable
    }
}

/// Queue the flight on the firmware worker. FLIGHT_STATE is set last before the queue call: the worker may run the job before the call
/// returns.
#[cfg(not(test))]
unsafe fn stock_submit() -> Submit {
    let worker = PLATFORM.worker();
    if worker == 0 {
        // the worker object does not exist yet: ask again
        return Submit::Busy;
    }
    // volatile stores: a plain loop would become a memset call
    write_volatile(addr_of_mut!(FN[0]), 0);
    write_volatile(addr_of_mut!(FN[1]), 0);
    write_volatile(
        addr_of_mut!(FN[2]),
        DevAddr::of_code(manager as *const ()).get(),
    );
    write_volatile(
        addr_of_mut!(FN[3]),
        DevAddr::of_code(invoker as *const ()).get(),
    );
    let mut i = 0;
    while i < 8 {
        write_volatile(addr_of_mut!(DONE[i]), 0);
        i += 1;
    }
    compiler_fence(Ordering::SeqCst);
    write_volatile(addr_of_mut!(FLIGHT_STATE), FLIGHT_RUN);
    PLATFORM.worker_queue(
        worker,
        b"DkJob\0".as_ptr(),
        addr_of_mut!(FN) as *mut c_void,
        addr_of_mut!(DONE) as *mut c_void,
    );
    Submit::Queued
}

/// Host test variant: records the submission; the test runs `run_flight` itself.
#[cfg(test)]
pub static TEST_STOCK_DECLARED: UiTask<Cell<bool>> = UiTask::new(Cell::new(true));
#[cfg(test)]
pub static mut TEST_WORKER: bool = true;
#[cfg(test)]
pub static mut TEST_SUBMITS: u32 = 0;
#[cfg(test)]
unsafe fn stock_submit() -> Submit {
    let _ = (
        manager as extern "C" fn(*mut u32, *const u32, i32) -> i32,
        invoker as extern "C" fn(*const u8),
    );
    let _ = (
        addr_of_mut!(FN) as *mut c_void,
        addr_of_mut!(DONE) as *mut c_void,
    );
    if !TEST_WORKER {
        return Submit::Busy;
    }
    TEST_SUBMITS += 1;
    write_volatile(addr_of_mut!(FLIGHT_STATE), FLIGHT_RUN);
    Submit::Queued
}

/// The job could not be run: no executor. Its own status, and one log line per boot.
unsafe fn unavailable(job: Job) {
    if !UNAVAILABLE_LOGGED.get().replace(true) {
        crate::dlog::ev(
            logk::JOB_NO_EXECUTOR,
            logk::F_ERROR,
            [EXECUTOR.get().get() as u32, 0, 0, 0, 0],
        );
    }
    deliver(job, E_NO_EXECUTOR);
}

/// The jobs of record `rec` that are still in the table, for a test.
#[cfg(test)]
pub unsafe fn jobs_of(rec: usize) -> usize {
    (*addr_of_mut!(TABLE))
        .iter()
        .filter(|j| j.state != FREE && j.owner == rec as u8 + 1)
        .count()
}

/// Call `done` of a freed entry in the UI task with the module's source set.
unsafe fn deliver(job: Job, status: i32) {
    if job.quiet {
        return;
    }
    if let Some(done) = job.done {
        if job.owner != 0 {
            ModuleCall::run(job.owner as usize - 1, crate::dlog::PHASE_CALLBACK, || {
                done(job.ctx, status)
            });
        } else {
            done(job.ctx, status);
        }
    }
}

fn next_seq() -> u32 {
    unsafe {
        NEXT_SEQ = NEXT_SEQ.wrapping_add(1);
        NEXT_SEQ
    }
}

/// Add a job. Returns its id (> 0), `E_CONTRACT` for a null step, `E_BUSY` when all entries are in use.
pub unsafe fn post(
    owner: u8,
    step: Option<JobStepFn>,
    done: Option<JobDoneFn>,
    ctx: *mut u8,
) -> i32 {
    if step.is_none() {
        return E_CONTRACT;
    }
    locked(|| {
        let mut i = 0;
        while i < JOBS {
            if TABLE[i].state == FREE {
                NEXT_ID = NEXT_ID.wrapping_add(1) & 0x7fff_ffff;
                if NEXT_ID == 0 {
                    NEXT_ID = 1;
                }
                TABLE[i] = Job {
                    id: NEXT_ID,
                    owner,
                    step,
                    done,
                    ctx,
                    state: QUEUED,
                    cancelled: false,
                    quiet: false,
                    seq: next_seq(),
                };
                return NEXT_ID as i32;
            }
            i += 1;
        }
        E_BUSY
    })
}

/// Adapter entry (owner 0): queue a job on the background worker. `step` and `done` are function addresses (`JobStepFn`, `JobDoneFn`);
/// `done` may be 0. Returns a job id > 0, `E_CONTRACT` for a null step, `E_BUSY` when the queue is full. Task context: UI task.
#[no_mangle]
pub unsafe extern "C" fn dkrt_job_post(step: usize, done: usize, ctx: *mut u8) -> i32 {
    post(
        0,
        dkrt_abi::dev_fn_or_none!(step),
        dkrt_abi::dev_fn_or_none!(done),
        ctx,
    )
}

/// Adapter entry (owner 0): cancel a job posted with `dkrt_job_post`. Returns 0 or `E_NOT_FOUND`.
#[no_mangle]
pub unsafe extern "C" fn dkrt_job_cancel(id: u32) -> i32 {
    cancel(0, id)
}

/// Cancel a job of `owner`. A queued job gets its `done(JOB_E_CANCELLED)` at the next tick; a running one stops after its
/// current step. Returns 0, or `E_NOT_FOUND` for an unknown id or another owner's job.
pub unsafe fn cancel(owner: u8, id: u32) -> i32 {
    if id == 0 {
        return E_NOT_FOUND;
    }
    locked(|| {
        let mut i = 0;
        while i < JOBS {
            let j = &mut TABLE[i];
            if j.state != FREE && j.id == id && j.owner == owner {
                j.cancelled = true;
                if j.state == RUNNING {
                    write_volatile(addr_of_mut!(FLIGHT_CANCEL), 1);
                }
                return OK;
            }
            i += 1;
        }
        E_NOT_FOUND
    })
}

/// Loader calls it before an unload frees `rec`'s memory. The owner's queued jobs are dropped without `done`. False: its job is
/// on the worker; it is cancelled and gets no `done`, and the caller keeps the module memory (`E_BUSY`) until a later call
/// returns true.
pub unsafe fn retire(rec: usize) -> bool {
    let owner = rec as u8 + 1;
    locked(|| {
        let mut busy = false;
        let mut i = 0;
        while i < JOBS {
            let j = &mut TABLE[i];
            if j.state != FREE && j.owner == owner {
                if j.state == RUNNING {
                    j.cancelled = true;
                    j.quiet = true;
                    write_volatile(addr_of_mut!(FLIGHT_CANCEL), 1);
                    busy = true;
                } else {
                    *j = EMPTY;
                }
            }
            i += 1;
        }
        !busy
    })
}

/// UI task, once per pass: collect the finished flight, then submit the oldest queued job.
pub unsafe fn tick() {
    // 1. the flight ended: requeue it at the end, or finish it
    if read_volatile(addr_of!(FLIGHT_STATE)) == FLIGHT_END {
        compiler_fence(Ordering::SeqCst);
        let result = read_volatile(addr_of!(FLIGHT_RESULT));
        let idx = read_volatile(addr_of!(FLIGHT_IDX));
        write_volatile(addr_of_mut!(FLIGHT_STATE), FLIGHT_NONE);
        let finished = locked(|| {
            let j = &mut TABLE[idx];
            if result == JOB_MORE && !j.cancelled {
                j.state = QUEUED;
                j.seq = next_seq();
                None
            } else {
                let status = if j.cancelled { JOB_E_CANCELLED } else { result };
                let c = *j;
                *j = EMPTY;
                Some((c, status))
            }
        });
        if let Some((job, status)) = finished {
            deliver(job, status);
        }
    }
    // 2. cancelled jobs that never ran
    let mut i = 0;
    while i < JOBS {
        let dropped = locked(|| {
            let j = &mut TABLE[i];
            if j.state == QUEUED && j.cancelled {
                let c = *j;
                *j = EMPTY;
                Some(c)
            } else {
                None
            }
        });
        if let Some(job) = dropped {
            deliver(job, JOB_E_CANCELLED);
        }
        i += 1;
    }
    // 3. nothing in flight: submit the oldest queued job
    if read_volatile(addr_of!(FLIGHT_STATE)) != FLIGHT_NONE {
        return;
    }
    let pick = locked(|| {
        let mut best: Option<usize> = None;
        let mut i = 0;
        while i < JOBS {
            if TABLE[i].state == QUEUED {
                best = match best {
                    Some(b) if (TABLE[i].seq.wrapping_sub(TABLE[b].seq) as i32) >= 0 => Some(b),
                    _ => Some(i),
                };
            }
            i += 1;
        }
        if let Some(b) = best {
            TABLE[b].state = RUNNING;
            write_volatile(addr_of_mut!(FLIGHT_STEP), TABLE[b].step);
            write_volatile(addr_of_mut!(FLIGHT_CTX), TABLE[b].ctx);
            write_volatile(addr_of_mut!(FLIGHT_IDX), b);
            write_volatile(addr_of_mut!(FLIGHT_CANCEL), 0);
        }
        best
    });
    if let Some(b) = pick {
        match submit() {
            Submit::Queued => {}
            // no room now: the job goes back to the queue with its place and the next pass asks again
            Submit::Busy => locked(|| TABLE[b].state = QUEUED),
            Submit::Unavailable => {
                let job = locked(|| {
                    let c = TABLE[b];
                    TABLE[b] = EMPTY;
                    c
                });
                unavailable(job);
            }
        }
    }
}

/// Host test helper: empty the queue and the flight.
#[cfg(test)]
pub(crate) unsafe fn test_reset() {
    TABLE = [EMPTY; JOBS];
    NEXT_ID = 0;
    NEXT_SEQ = 0;
    FLIGHT_STATE = FLIGHT_NONE;
    FLIGHT_CANCEL = 0;
    TEST_WORKER = true;
    TEST_STOCK_DECLARED.get().set(true);
    EXECUTOR.get().set(Executor::Unset);
    UNAVAILABLE_LOGGED.get().set(false);
    TEST_SUBMITS = 0;
    crate::io::test_reset();
}

/// Host test helper: the executor runs one budget of the flight (on the I/O task: one round, in which each runnable I/O job has a step).
#[cfg(test)]
pub(crate) unsafe fn test_run_flight() {
    if FLIGHT_STATE == FLIGHT_RUN {
        if EXECUTOR.get().get() == Executor::Io {
            crate::io::test_round();
        } else {
            run_flight();
        }
    }
}

/// Host test helper: one UI pass, then the executor runs what the pass submitted.
#[cfg(test)]
pub(crate) unsafe fn test_pump() {
    tick();
    test_run_flight();
}

#[cfg(test)]
mod tests;
