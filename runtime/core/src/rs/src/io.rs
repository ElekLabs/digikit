//! The runtime-owned I/O task (docs/plans/usb-fast.md 3.2). A module posts a job with `io_post`: a step function, a done function and a context.
//! The step runs on one RTOS task that the runtime creates on the first post, may block and may call `file_*` (`store_writer.rs`). The
//! queue holds no knowledge of what a job does.
//!
//! Step contract: `step(ctx)` returns `IO_MORE` to be called again, `IO_WAIT` to sleep until `io_wake(id)`, 0 when finished, or a negative error.
//! `done(ctx, status)` is called exactly once in the UI task with the final status, or `IO_E_CANCELLED` after a cancel. A module that is being
//! unloaded gets no `done` (see `retire`).
//!
//! The task: priority 3 (below the UI task at 6 and the MIDI task at 7, near the stock sample loader), a static TCB and stack, created once and
//! never deleted. It sleeps on a semaphore that every post and wake posts (ISR-safe); one wake may stand for several events, so after each
//! wake it runs the jobs until none is runnable (round robin between them, one step each time round).
//!
//! The values `IO_MORE`, `IO_WAIT` and `IO_E_CANCELLED` must match sdk/include/dk/platform/io.h.
//!
//! Rules: no `match` on integers, no `core::fmt`, no slice indexing; a step runs on a 16 KiB stack.

use crate::module_call::ModuleCall;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::dev_addr::DevAddr;
use dkrt_sdk::api::{IoDoneFn, IoStepFn};
use dkrt_sdk::*;

pub const IO_MORE: i32 = 1;
pub const IO_WAIT: i32 = 2;
pub const IO_E_CANCELLED: i32 = -81;

/// Jobs at once.
const JOBS: usize = 8;
/// Priority of the task (0 to 15, higher wins): UI 6, MIDI 7, the stock sample loader 3.
const PRIORITY: u32 = 3;
const STACK_BYTES: usize = 0x4000;
const TCB_BYTES: usize = 0x60;

const FREE: u8 = 0;
/// Waits for its turn.
const RUN: u8 = 1;
/// Its step returned `IO_WAIT`: sleeping until `io_wake`.
const WAIT: u8 = 2;
/// Its step is running now (the task is inside it).
const STEP: u8 = 3;
/// Finished or cancelled: waits for `done` in the UI task.
const END: u8 = 4;

#[derive(Clone, Copy)]
struct Job {
    id: u32,
    /// Source index of the posting module (record index + 1); 0: the runtime or an adapter.
    owner: u8,
    step: Option<IoStepFn>,
    done: Option<IoDoneFn>,
    ctx: *mut u8,
    state: u8,
    /// A wake that came while the step was running or the job was queued: the next `IO_WAIT` does not sleep.
    woken: bool,
    cancelled: bool,
    /// The owner is being unloaded: free the entry without calling `done`.
    quiet: bool,
    status: i32,
    /// Queue order: the lowest `seq` among the runnable jobs goes first.
    seq: u32,
}

const EMPTY: Job = Job {
    id: 0,
    owner: 0,
    step: None,
    done: None,
    ctx: core::ptr::null_mut(),
    state: FREE,
    woken: false,
    cancelled: false,
    quiet: false,
    status: 0,
    seq: 0,
};

/// Changed under an interrupt mask (the task, the UI task, an ISR and the MIDI task all touch it).
static mut TABLE: [Job; JOBS] = [EMPTY; JOBS];
static mut NEXT_ID: u32 = 0;
static mut NEXT_SEQ: u32 = 0;

/// The context of the step that runs now: its owner and job id. `STEP_ID` 0: no step runs.
static mut STEP_ID: u32 = 0;
static mut STEP_OWNER: u8 = 0;
/// A `file_*` call of the running step met a busy store (`note_busy`): `drain` sleeps a moment before it runs a step that returns `IO_MORE`.
static mut STEP_BUSY: bool = false;

/// The TCB of the I/O task.
fn io_tcb() -> u32 {
    unsafe { DevAddr::of_static(addr_of!(DKRT_IO_TASK.tcb)).get() }
}

/// The kernel's current task (its TCB address).
pub unsafe fn current_task() -> u32 {
    kernel::current_task()
}

/// The owner of the I/O step that runs now, or `None`: `file_*` accept only that context. The running task must be the I/O task (the kernel's
/// current-TCB pointer is ours): code of any module in the UI or MIDI task while a step is blocked is not the step.
pub fn step_owner() -> Option<u8> {
    unsafe {
        if read_volatile(addr_of!(STEP_ID)) == 0 || current_task() != io_tcb() {
            None
        } else {
            Some(read_volatile(addr_of!(STEP_OWNER)))
        }
    }
}

/// A `file_*` call of the running step answered E_BUSY.
pub fn note_busy() {
    unsafe { write_volatile(addr_of_mut!(STEP_BUSY), true) }
}

/// The job whose step runs now (0: none).
pub fn step_job() -> u32 {
    unsafe { read_volatile(addr_of!(STEP_ID)) }
}

/// Host tests: run `f` as the step of a job of `owner` in the I/O task (what `step_owner` and `step_job` see), without a job table entry: the `file_*`
/// calls of the store writer accept only that context.
#[cfg(test)]
pub(crate) unsafe fn test_in_step<R>(owner: u8, f: impl FnOnce() -> R) -> R {
    TEST_CURRENT = io_tcb();
    write_volatile(addr_of_mut!(STEP_OWNER), owner);
    write_volatile(addr_of_mut!(STEP_ID), 1);
    let r = f();
    write_volatile(addr_of_mut!(STEP_ID), 0);
    r
}

unsafe fn locked<T>(f: impl FnOnce() -> T) -> T {
    dkrt_abi::platform::locked(&crate::platform::PLATFORM, f)
}

fn next_seq() -> u32 {
    unsafe {
        NEXT_SEQ = NEXT_SEQ.wrapping_add(1);
        NEXT_SEQ
    }
}

// ---- the kernel ---------------------------------------------------------------------------------------------------------------

/// The task's stack, TCB and semaphore in one static (the kernel writes them from firmware code: the write-watch of the proofs leaves the object out,
/// tests/regression/runtime/write-safety.ts). The semaphore is 8 bytes: a flag and the one waiting TCB.
#[repr(C, align(16))]
pub struct IoTask {
    stack: [u8; STACK_BYTES],
    tcb: [u8; TCB_BYTES],
    sem: [u32; 2],
}
#[no_mangle]
pub static mut DKRT_IO_TASK: IoTask = IoTask {
    stack: [0; STACK_BYTES],
    tcb: [0; TCB_BYTES],
    sem: [0; 2],
};
/// 0: no task, 1: being created, 2: it exists.
static mut TASK_UP: u32 = 0;

#[cfg(not(test))]
mod kernel {
    use super::*;
    use crate::platform::PLATFORM;
    use dkrt_abi::platform::Tasking;

    /// Create and start the task. False: the kernel refused.
    pub unsafe fn create() -> bool {
        PLATFORM.sem_init(addr_of_mut!(DKRT_IO_TASK.sem) as *mut u32, 0);
        let tcb = DevAddr::of_static(addr_of_mut!(DKRT_IO_TASK.tcb)).get();
        if !PLATFORM.task_create(
            tcb,
            DevAddr::of_code(entry as *const ()).get(),
            PRIORITY,
            DevAddr::of_static(addr_of_mut!(DKRT_IO_TASK.stack)).get(),
            STACK_BYTES as u32,
        ) {
            return false;
        }
        PLATFORM.task_start(tcb);
        true
    }

    /// The current task's TCB address (the kernel's pointer variable).
    pub unsafe fn current_task() -> u32 {
        PLATFORM.current_task()
    }

    /// Sleep 1 ms (task context).
    pub unsafe fn pause() {
        PLATFORM.sleep_us(1000);
    }

    /// Sleep until a post (task context).
    pub unsafe fn pend() {
        PLATFORM.sem_pend(addr_of_mut!(DKRT_IO_TASK.sem) as *mut u32);
    }

    /// Wake the task: sets the flag and reschedules. ISR-safe.
    pub unsafe fn post() {
        PLATFORM.sem_post(addr_of_mut!(DKRT_IO_TASK.sem) as *mut u32);
    }
}

/// Host tests: a fake kernel that counts and refuses on request; the test calls `drain` itself.
#[cfg(test)]
pub static mut TEST_REFUSE: bool = false;
#[cfg(test)]
pub static mut TEST_CREATES: u32 = 0;
#[cfg(test)]
pub static mut TEST_POSTS: u32 = 0;
#[cfg(test)]
pub static mut TEST_PAUSES: u32 = 0;
/// The fake kernel's current task: the I/O task unless a test says another.
#[cfg(test)]
pub static mut TEST_CURRENT: u32 = 0;
#[cfg(test)]
mod kernel {
    use super::*;

    pub unsafe fn create() -> bool {
        let _ = (
            entry as extern "C" fn() -> !,
            addr_of_mut!(DKRT_IO_TASK),
            PRIORITY,
        );
        if TEST_REFUSE {
            return false;
        }
        TEST_CREATES += 1;
        true
    }

    pub unsafe fn pend() {}

    pub unsafe fn post() {
        TEST_POSTS += 1;
    }

    pub unsafe fn pause() {
        TEST_PAUSES += 1;
    }

    pub unsafe fn current_task() -> u32 {
        TEST_CURRENT
    }
}

/// The task's entry: it never returns.
extern "C" fn entry() -> ! {
    unsafe {
        loop {
            kernel::pend();
            drain();
        }
    }
}

/// Host tests of other queues (`worker`): empty the table and the fake kernel, then run the task's loop body by hand.
#[cfg(test)]
pub(crate) unsafe fn test_reset() {
    TABLE = [EMPTY; JOBS];
    NEXT_ID = 0;
    NEXT_SEQ = 0;
    STEP_ID = 0;
    TASK_UP = 0;
    TEST_REFUSE = false;
    TEST_CREATES = 0;
    TEST_POSTS = 0;
    TEST_PAUSES = 0;
    TEST_CURRENT = io_tcb();
    STEP_BUSY = false;
}

/// Host tests: the task wakes and runs what is runnable.
#[cfg(test)]
pub(crate) unsafe fn test_drain() {
    drain();
}

/// Host tests: one round of the task: every job that is runnable now gets one step, in turn.
#[cfg(test)]
pub(crate) unsafe fn test_round() {
    let runnable = (*addr_of!(TABLE)).iter().filter(|j| j.state == RUN).count();
    for _ in 0..runnable {
        run_one();
    }
}

/// Run the runnable jobs, one step each in turn, until none is runnable.
unsafe fn drain() {
    while run_one() {}
}

/// Run one step of the job whose turn it is. False: no job is runnable.
unsafe fn run_one() -> bool {
    let pick = locked(|| {
        let mut best: Option<usize> = None;
        let mut i = 0;
        while i < JOBS {
            if TABLE[i].state == RUN {
                best = match best {
                    Some(b) if (TABLE[i].seq.wrapping_sub(TABLE[b].seq) as i32) >= 0 => Some(b),
                    _ => Some(i),
                };
            }
            i += 1;
        }
        match best {
            Some(b) => {
                TABLE[b].state = STEP;
                write_volatile(addr_of_mut!(STEP_OWNER), TABLE[b].owner);
                write_volatile(addr_of_mut!(STEP_ID), TABLE[b].id);
                Some((b, TABLE[b].step, TABLE[b].ctx))
            }
            None => None,
        }
    });
    let (b, step, ctx) = match pick {
        Some(p) => p,
        None => return false,
    };
    write_volatile(addr_of_mut!(STEP_BUSY), false);
    let result = match step {
        Some(f) => f(ctx),
        None => IO_E_CANCELLED,
    };
    crate::aux::step_end();
    // a step that met a busy store and asks to run again waits a moment first (a step that never met one runs again at once)
    if result == IO_MORE && read_volatile(addr_of!(STEP_BUSY)) {
        kernel::pause();
    }
    let id = read_volatile(addr_of!(STEP_ID));
    write_volatile(addr_of_mut!(STEP_ID), 0);
    let ended = locked(|| {
        let j = &mut TABLE[b];
        if j.cancelled || (result != IO_MORE && result != IO_WAIT) {
            j.status = if j.cancelled { IO_E_CANCELLED } else { result };
            j.state = END;
            true
        } else if result == IO_MORE {
            j.state = RUN;
            j.seq = next_seq();
            false
        } else if j.woken {
            j.woken = false;
            j.state = RUN;
            j.seq = next_seq();
            false
        } else {
            j.state = WAIT;
            false
        }
    });
    if ended {
        crate::store_writer::end_job(id);
    }
    true
}

// ---- the API ------------------------------------------------------------------------------------------------------------------

/// Create the task when it does not exist yet. The kernel call is made outside the interrupt mask: `TASK_UP` is 1 while one poster creates it
/// (another poster then gets `false`, `E_BUSY`: it asks again) and 2 once it exists.
unsafe fn ensure_task() -> bool {
    let first = locked(|| {
        let up = read_volatile(addr_of!(TASK_UP));
        if up == 0 {
            write_volatile(addr_of_mut!(TASK_UP), 1);
        }
        up
    });
    if first == 2 {
        return true;
    }
    if first == 1 {
        return false;
    }
    let ok = kernel::create();
    locked(|| write_volatile(addr_of_mut!(TASK_UP), if ok { 2 } else { 0 }));
    ok
}

/// Add a job. Returns its id (> 0), `E_CONTRACT` for a null step, `E_BUSY` when all entries are in use or another poster is creating the task,
/// `E_NOT_FOUND` when the kernel refused the task. Task context.
pub unsafe fn post(owner: u8, step: Option<IoStepFn>, done: Option<IoDoneFn>, ctx: *mut u8) -> i32 {
    if step.is_none() {
        return E_CONTRACT;
    }
    if !ensure_task() {
        return if read_volatile(addr_of!(TASK_UP)) == 1 {
            E_BUSY
        } else {
            E_NOT_FOUND
        };
    }
    let id = locked(|| {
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
                    state: RUN,
                    woken: false,
                    cancelled: false,
                    quiet: false,
                    status: 0,
                    seq: next_seq(),
                };
                return NEXT_ID as i32;
            }
            i += 1;
        }
        E_BUSY
    });
    if id > 0 {
        kernel::post();
    }
    id
}

/// Cancel a job of `owner`: a job that waits or sleeps never runs again and gets `done(IO_E_CANCELLED)` at the next UI pass; a running one
/// stops after its step returns. Returns 0, or `E_NOT_FOUND` for an unknown id or another owner's job.
pub unsafe fn cancel(owner: u8, id: i32) -> i32 {
    if id <= 0 {
        return E_NOT_FOUND;
    }
    let found = locked(|| {
        let mut i = 0;
        while i < JOBS {
            let j = &mut TABLE[i];
            if j.state != FREE && j.state != END && j.id == id as u32 && j.owner == owner {
                j.cancelled = true;
                if j.state != STEP {
                    j.status = IO_E_CANCELLED;
                    j.state = END;
                }
                return Some(j.state == END);
            }
            i += 1;
        }
        None
    });
    match found {
        Some(ended) => {
            if ended {
                crate::store_writer::end_job(id as u32);
            }
            OK
        }
        None => E_NOT_FOUND,
    }
}

/// Wake the job `id` (any owner): its next turn comes, or, when its step is still running or it was not yet run, its next `IO_WAIT` does not
/// sleep. Unknown ids are ignored. Safe in an interrupt handler.
pub fn wake(id: i32) {
    if id <= 0 {
        return;
    }
    let hit = unsafe {
        locked(|| {
            let mut i = 0;
            while i < JOBS {
                let j = &mut TABLE[i];
                if j.id == id as u32 && (j.state == RUN || j.state == WAIT || j.state == STEP) {
                    if j.state == WAIT {
                        j.state = RUN;
                        j.seq = next_seq();
                    } else {
                        j.woken = true;
                    }
                    return true;
                }
                i += 1;
            }
            false
        })
    };
    if hit {
        unsafe { kernel::post() };
    }
}

/// `dkrt_io_wake(id)`: `wake` for an adapter (core/usb-bulk calls it from the USB interrupt when a buffer is full). Safe in an interrupt handler.
#[no_mangle]
pub extern "C" fn dkrt_io_wake(id: i32) {
    wake(id)
}

/// Loader calls it before an unload frees `rec`'s memory. The owner's waiting, sleeping and finished jobs are dropped without `done`. False: its
/// step is running; the job is cancelled and gets no `done`, and the caller keeps the module memory (`E_BUSY`) until a later call returns true.
pub unsafe fn retire(rec: usize) -> bool {
    let owner = rec as u8 + 1;
    let mut dropped = [0u32; JOBS];
    let (busy, n) = locked(|| {
        let mut busy = false;
        let mut n = 0;
        let mut i = 0;
        while i < JOBS {
            let j = &mut TABLE[i];
            if j.state != FREE && j.owner == owner {
                if j.state == STEP {
                    j.cancelled = true;
                    j.quiet = true;
                    busy = true;
                } else {
                    dropped[n] = j.id;
                    n += 1;
                    *j = EMPTY;
                }
            }
            i += 1;
        }
        (busy, n)
    });
    let mut k = 0;
    while k < n {
        crate::store_writer::end_job(dropped[k]);
        k += 1;
    }
    !busy
}

/// UI task, once per pass: call `done` of the finished jobs.
pub unsafe fn tick() {
    let mut i = 0;
    while i < JOBS {
        let ended = locked(|| {
            let j = &mut TABLE[i];
            if j.state == END {
                let c = *j;
                *j = EMPTY;
                Some(c)
            } else {
                None
            }
        });
        if let Some(job) = ended {
            deliver(job);
        }
        i += 1;
    }
}

/// Call `done` of a freed entry in the UI task with the module's source set.
unsafe fn deliver(job: Job) {
    if job.quiet {
        return;
    }
    if let Some(done) = job.done {
        if job.owner != 0 {
            ModuleCall::run(job.owner as usize - 1, crate::dlog::PHASE_CALLBACK, || {
                done(job.ctx, job.status)
            });
        } else {
            done(job.ctx, job.status);
        }
    }
}

#[cfg(test)]
mod tests;
