use super::window_ask::WINDOW_MAX;
use super::*;
use crate::events::PoolEvent;
use crate::peak_windows::peak_job::{BUSY_STEPS_MAX, RUNNING};
use core::cell::{Cell, RefCell};
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::sample_tracks::{Handle, PATH};
use dkrt_sdk::{E_CONTRACT, E_RANGE};
use dkrt_test_support::FakeCore;
use std::boxed::Box;
use std::vec::Vec;

std::thread_local! {
    /// The `PeakDone` events the job-end entry made, for the test to apply as the owner would.
    static ENDED: RefCell<Vec<PoolEvent>> = const { RefCell::new(Vec::new()) };
    /// The test adapter: `HOOK_MORE` steps ask for more, then it fills two values and ends with `HOOK_END`.
    static HOOK_MORE: Cell<u32> = const { Cell::new(0) };
    static HOOK_END: Cell<i32> = const { Cell::new(0) };
}

unsafe extern "C" fn test_hook(
    _h: *const Handle,
    _path: *const u8,
    first: u32,
    frames: u32,
    _columns: u32,
    out: *mut i16,
    cursor: *mut u32,
) -> i32 {
    if HOOK_MORE.with(|m| m.get()) > 0 {
        HOOK_MORE.with(|m| m.set(m.get() - 1));
        return 1;
    }
    *out = -5;
    *out.add(1) = 7;
    *cursor = first + frames;
    HOOK_END.with(|e| e.get())
}

/// The job-end entry of the tests: the cell takes the end, and the event waits for the test to apply it (the file's entry posts it to the owner).
unsafe extern "C" fn test_done(ctx: *mut u8, status: i32) {
    PeakJob::end(ctx, status);
    ENDED.with(|e| e.borrow_mut().push(PoolEvent::PeakDone));
}

/// The token of the made-up entry.
const TOKEN: u32 = 1;

/// The made-up entry of client 0: 2000 frames, read by the test adapter.
fn target() -> Target {
    Target {
        client: 0,
        handle: Handle {
            id: 1,
            token: 7,
            base_l: 0x1000,
            base_r: 0x2000,
            frames: 2000,
            rate: 48000,
            channels: 2,
        },
        path: [0; PATH + 1],
        stamp: 0,
        source: WindowSource::Adapter(test_hook),
    }
}

/// The question for 1000 frames from `first` of entry 0, in 4 columns.
fn ask(first: u32) -> WindowAsk {
    WindowAsk::new(Entry::new(1, 0, TOKEN), first, 1000, 4)
}

/// The windows of the owner, with the jobs' cells outside them, over a made-up entry.
struct Fixture {
    core: FakeCore,
    pw: Box<PeakWindows>,
    /// The entry holds another load now.
    gone: bool,
}

fn fixture() -> Fixture {
    HOOK_MORE.with(|m| m.set(0));
    HOOK_END.with(|e| e.set(0));
    ENDED.with(|e| e.borrow_mut().clear());
    let jobs: &'static PeakJobs = Box::leak(Box::new(PeakJobs::new()));
    Fixture {
        core: FakeCore::new(),
        pw: Box::new(PeakWindows::new(JobLink::new(jobs, test_done))),
        gone: false,
    }
}

fn key(first: u32) -> Key {
    Key {
        client: 0,
        index: 0,
        token: TOKEN,
        first,
        frames: 1000,
        columns: 4,
        width: 0,
    }
}

impl Fixture {
    /// One call of `sample_pool_peaks_window` with a valid request.
    fn lookup(&mut self, first: u32, out: &mut [i16; 8]) -> i32 {
        // SAFETY: the buffer is a local of the caller
        let answer = unsafe { Answer::new(out.as_mut_ptr().cast(), 16) };
        self.pw
            .window(&self.core, Ok(target()), &ask(first), answer)
    }

    /// One pass of the job task. The ends of jobs are events: they are applied by `apply_ends`, as the owner does after the call they arrived in.
    fn pump(&self) {
        // SAFETY: the test's jobs are the cells of this fixture
        unsafe { self.core.job_pump() };
    }

    fn apply_ends(&mut self) {
        let events: Vec<PoolEvent> = ENDED.with(|e| e.borrow_mut().drain(..).collect());
        for event in events {
            assert_eq!(event, PoolEvent::PeakDone);
            let gone = self.gone;
            self.pw.finish(
                &self.core,
                Some(WindowSource::Adapter(test_hook)),
                |_, _, _| !gone,
                |_| {},
            );
        }
    }

    fn state(&self) -> State {
        self.pw.win.state
    }

    fn cell(&self) -> &PeakJob {
        &self.pw.link.cells().job
    }

    fn phase(&self) -> u32 {
        self.cell().phase.phase()
    }

    fn cursor(&self) -> u32 {
        unsafe { (*self.cell().data.get()).cursor }
    }
}

/// A call with a fault is refused and posts no job: the entry first, then the arguments and the buffer, then the range.
#[test]
fn a_refused_call_posts_no_job() {
    let mut f = fixture();
    let mut buf = [0i16; 600];
    let p = buf.as_mut_ptr().cast::<u8>();
    let max = WINDOW_MAX as u32;
    // SAFETY: the buffer outlives the calls; the sizes are within it
    let (good, null, odd, short, big) = unsafe {
        (
            Answer::new(p, 16),
            Answer::new(core::ptr::null_mut(), 16),
            Answer::new(p.add(1), 16),
            Answer::new(p, 15),
            Answer::new(p, max * 4),
        )
    };
    let of =
        |first, frames, columns| WindowAsk::new(Entry::new(1, 0, TOKEN), first, frames, columns);
    let rows = [
        (of(0, 10, 4), null, E_CONTRACT),
        (of(0, 10, 4), odd, E_CONTRACT),
        (of(0, 10, 4), short, E_CONTRACT),
        (of(0, 10, 0), good, E_CONTRACT),
        (of(0, 200, max + 1), big, E_CONTRACT),
        (of(0, 0, 4), good, E_CONTRACT),
        (of(1991, 10, 4), good, E_RANGE),
    ];
    for (i, (ask, answer, want)) in rows.into_iter().enumerate() {
        let got = f.pw.window(&f.core, Ok(target()), &ask, answer);
        assert_eq!(got, want, "row {i}");
    }
    assert_eq!(f.pw.window(&f.core, Err(-7), &of(0, 0, 0), null), -7);
    assert_eq!(f.core.jobs_queued(), 0);
    // the widest window of the last frames is taken
    assert_eq!(
        f.pw.window(&f.core, Ok(target()), &of(1800, 200, max), big),
        0
    );
}

#[test]
fn new_key_posts_a_job_and_same_key_waits() {
    let mut f = fixture();
    let mut out = [0i16; 8];
    assert_eq!(f.lookup(0, &mut out), 0);
    assert_eq!(f.state(), State::Pending);
    let job = f.pw.win.job;
    assert_eq!(f.lookup(0, &mut out), 0);
    assert_eq!(f.pw.win.job, job);
    assert!(!f.pw.win.has_next);
}

#[test]
fn steps_then_the_end_event_make_it_ready_and_copy() {
    let mut f = fixture();
    HOOK_MORE.with(|m| m.set(2));
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    f.pump();
    f.pump();
    f.pump();
    assert_eq!(f.state(), State::Pending);
    f.pump();
    f.apply_ends();
    assert_eq!(f.state(), State::Ready);
    assert_eq!(f.cursor(), 1000);
    assert_eq!(f.lookup(0, &mut out), 4);
    assert_eq!(out[..2], [-5, 7]);
}

#[test]
fn key_change_while_pending_cancels_and_restarts() {
    let mut f = fixture();
    HOOK_MORE.with(|m| m.set(100));
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    let first_job = f.pw.win.job;
    f.pump();
    assert_eq!(f.lookup(500, &mut out), 0);
    assert!(f.pw.win.has_next);
    f.pump(); // the old job ends cancelled; its end event starts the new one
    f.apply_ends();
    assert!(!f.pw.win.has_next);
    assert_eq!(f.state(), State::Pending);
    assert_ne!(f.pw.win.job, first_job);
    assert_eq!(f.pw.win.cur, key(500));
    assert_eq!(f.cursor(), 500);
    HOOK_MORE.with(|m| m.set(0));
    f.pump();
    f.pump();
    f.apply_ends();
    assert_eq!(f.state(), State::Ready);
    assert_eq!(f.lookup(500, &mut out), 4);
}

#[test]
fn failed_status_stays_until_the_key_changes() {
    let mut f = fixture();
    HOOK_END.with(|e| e.set(-3));
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    f.pump();
    f.pump();
    f.apply_ends();
    assert_eq!(f.state(), State::Failed(-3));
    let job = f.pw.win.job;
    assert_eq!(f.lookup(0, &mut out), -3);
    assert_eq!(f.pw.win.job, job);
    assert_eq!(f.lookup(1, &mut out), 0);
    assert_eq!(f.state(), State::Pending);
    assert_ne!(f.pw.win.job, job);
}

#[test]
fn cancelled_job_goes_idle() {
    let mut f = fixture();
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    assert_eq!(unsafe { f.core.job_cancel(0, f.pw.win.job) }, 0);
    f.pump();
    f.apply_ends();
    assert_eq!(f.state(), State::Idle);
}

#[test]
fn a_reloaded_slot_goes_idle() {
    let mut f = fixture();
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    // the entry holds no load of the key's token any more
    f.gone = true;
    f.pump();
    f.pump();
    f.apply_ends();
    assert_eq!(f.state(), State::Idle);
}

#[test]
fn reset_while_pending_ends_idle_after_the_job() {
    let mut f = fixture();
    HOOK_MORE.with(|m| m.set(100));
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    f.pump();
    f.pw.reset(&f.core, 0);
    assert_eq!(f.state(), State::Pending);
    f.pump();
    f.apply_ends();
    assert_eq!(f.state(), State::Idle);
    assert!(!f.pw.win.abandon);
}

#[test]
fn the_phase_hands_the_cell_between_the_tasks() {
    let mut f = fixture();
    HOOK_MORE.with(|m| m.set(1));
    let mut out = [0i16; 8];
    assert_eq!(f.phase(), IDLE);
    f.lookup(0, &mut out);
    assert_eq!(f.phase(), POSTED, "posted: the worker's");
    f.pump();
    assert_eq!(f.phase(), RUNNING, "the first step took it");
    f.pump();
    assert_eq!(
        f.phase(),
        RUNNING,
        "the last step ended; the runtime has not ended the job"
    );
    f.pump();
    assert_eq!(f.phase(), DONE, "the end of the job gave it back");
    // the end changed the cell and nothing in the owner: the window waits for the event
    assert_eq!(f.state(), State::Pending);
    f.apply_ends();
    assert_eq!(f.state(), State::Ready);
    assert_eq!(f.phase(), DONE, "the UI task may read the result");
    // another key starts the next job in the same cell
    f.lookup(500, &mut out);
    assert_eq!(f.phase(), POSTED);
}

#[test]
fn the_end_of_a_job_touches_no_window_state_and_a_step_outside_a_job_does_nothing() {
    let mut f = fixture();
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    f.pump();
    f.pump();
    assert_eq!(f.phase(), DONE);
    // the end changed the cell and nothing in the owner: the window waits for its event
    assert_eq!(f.state(), State::Pending);
    // a late step in a finished job's cell (the hook is still set) is refused and writes nothing
    unsafe {
        (*f.cell().data.get()).result[0] = 0;
        assert_eq!(step(f.cell() as *const PeakJob as *mut u8), E_CONTRACT);
        assert_eq!((*f.cell().data.get()).result[0], 0);
    }
    assert_eq!(f.phase(), DONE);
    // the same for a cell that never had a job
    let fresh = PeakJobs::new();
    unsafe { assert_eq!(step(&fresh.job as *const PeakJob as *mut u8), E_CONTRACT) };
    assert_eq!(fresh.job.phase.phase(), IDLE);
}

#[test]
fn a_store_that_stays_busy_ends_the_job_with_busy_and_the_next_ask_starts_another() {
    let mut f = fixture();
    HOOK_END.with(|e| e.set(dkrt_sdk::E_BUSY));
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    for _ in 0..BUSY_STEPS_MAX {
        f.pump();
    }
    f.apply_ends();
    assert_eq!(
        f.state(),
        State::Pending,
        "busy steps in a row are not a failure yet"
    );
    // the step that goes over the bound ends the job; the next pass of the queue reports it
    f.pump();
    f.pump();
    f.apply_ends();
    assert_eq!(f.state(), State::Failed(dkrt_sdk::E_BUSY));
    let job = f.pw.win.job;
    // busy is about the store, not the window: asked again, a new job starts, and a store that works then gives the columns
    HOOK_END.with(|e| e.set(0));
    assert_eq!(f.lookup(0, &mut out), 0);
    assert_eq!(f.state(), State::Pending);
    assert_ne!(f.pw.win.job, job);
    f.pump();
    f.pump();
    f.apply_ends();
    assert_eq!(f.lookup(0, &mut out), 4);
}

#[test]
fn a_busy_step_between_working_ones_does_not_add_up() {
    let mut f = fixture();
    let mut out = [0i16; 8];
    f.lookup(0, &mut out);
    // the counter of the cell starts over after every step that did not find the store busy
    unsafe { (*f.cell().data.get()).busy = BUSY_STEPS_MAX };
    HOOK_MORE.with(|m| m.set(1));
    f.pump();
    assert_eq!(unsafe { (*f.cell().data.get()).busy }, 0);
}
