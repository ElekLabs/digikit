//! The hand-off of the job between the UI task and the worker task, by its phase word.
use super::*;
use core::cell::Cell;
use dkrt_test_support::FakeCore;

std::thread_local! {
    /// The steps that still ask for more before the test adapter fills the columns.
    static MORE: Cell<u32> = const { Cell::new(0) };
}

unsafe extern "C" fn window_step(
    _: *const Handle,
    _: *const u8,
    first: u32,
    frames: u32,
    _: u32,
    out: *mut i16,
    cursor: *mut u32,
) -> i32 {
    if MORE.with(|m| m.get()) > 0 {
        MORE.with(|m| m.set(m.get() - 1));
        return 1;
    }
    *out = -5;
    *cursor = first + frames;
    0
}

unsafe extern "C" fn end(ctx: *mut u8, status: i32) {
    PeakJob::end(ctx, status);
}

fn request(first: u32) -> WindowRequest {
    let mut req = WINDOW_REQUEST0;
    req.key.first = first;
    req.key.frames = 1000;
    req.key.columns = 4;
    req
}

fn start(core: &FakeCore, job: &PeakJob, first: u32) -> i32 {
    job.start(
        core,
        end,
        &request(first),
        WindowSource::Adapter(window_step),
    )
}

/// One pass of the job task.
fn pump(core: &FakeCore) {
    // SAFETY: the job outlives the passes of the test
    unsafe { core.job_pump() };
}

#[test]
fn the_phase_hands_the_cell_between_the_tasks() {
    MORE.with(|m| m.set(1));
    let core = FakeCore::new();
    let job = PeakJob::new();
    assert_eq!(job.phase.phase(), IDLE);
    assert!(start(&core, &job, 0) > 0);
    assert_eq!(job.phase.phase(), POSTED, "posted: the worker's");
    pump(&core);
    assert_eq!(job.phase.phase(), RUNNING, "the first step took it");
    pump(&core);
    assert_eq!(
        job.phase.phase(),
        RUNNING,
        "the last step ended; the runtime has not ended the job"
    );
    assert_eq!(job.status(), None);
    pump(&core);
    assert_eq!(job.phase.phase(), DONE, "the end of the job gave it back");
    assert_eq!(job.status(), Some(0));
    // SAFETY: no job is in flight
    unsafe {
        assert_eq!(job.cursor(), 1000);
        assert_eq!(job.pairs(1)[0][0], -5);
    }
    // the next job starts in the same cell, from its own first frame
    assert!(start(&core, &job, 500) > 0);
    assert_eq!(job.phase.phase(), POSTED);
    // SAFETY: one thread: no step runs beside the test
    assert_eq!(unsafe { job.cursor() }, 500);
}

#[test]
fn a_step_outside_a_job_does_nothing() {
    MORE.with(|m| m.set(0));
    let core = FakeCore::new();
    let job = PeakJob::new();
    let ctx = &job as *const PeakJob as *mut u8;
    // SAFETY: `ctx` is the job; no worker runs beside the test
    unsafe {
        assert_eq!(step(ctx), E_CONTRACT, "a cell that never had a job");
        assert_eq!(job.phase.phase(), IDLE);
        start(&core, &job, 0);
        pump(&core);
        pump(&core);
        (*job.data.get()).result[0] = 0;
        assert_eq!(step(ctx), E_CONTRACT, "a finished job");
        assert_eq!((*job.data.get()).result[0], 0);
    }
    assert_eq!(job.phase.phase(), DONE);
}

#[test]
fn a_busy_step_between_working_ones_does_not_add_up() {
    MORE.with(|m| m.set(1));
    let core = FakeCore::new();
    let job = PeakJob::new();
    start(&core, &job, 0);
    // the counter of the cell starts over after every step that did not find the store busy
    // SAFETY: one thread: no step runs beside the test
    unsafe { (*job.data.get()).busy = BUSY_STEPS_MAX };
    pump(&core);
    // SAFETY: as above
    assert_eq!(unsafe { (*job.data.get()).busy }, 0);
}
