use super::*;
use crate::test_lock::LOCK;

struct Script {
    tag: u32,
    calls: u32,
    /// Steps that return JOB_MORE before the job finishes with `end`.
    more: u32,
    end: i32,
    done_calls: u32,
    status: i32,
}

/// The executor under test: false the stock worker, true the runtime's I/O task. Both run the same contract tests (`both!`).
static mut MODE_IO: bool = false;

static mut ORDER: [u32; 32] = [0; 32];
static mut ORDER_N: usize = 0;

fn script(tag: u32, more: u32) -> Script {
    Script {
        tag,
        calls: 0,
        more,
        end: 0,
        done_calls: 0,
        status: 99,
    }
}

unsafe extern "C" fn step(ctx: *mut u8) -> i32 {
    let s = &mut *(ctx as *mut Script);
    s.calls += 1;
    ORDER[ORDER_N] = s.tag;
    ORDER_N += 1;
    if s.calls <= s.more {
        JOB_MORE
    } else {
        s.end
    }
}

unsafe extern "C" fn done(ctx: *mut u8, status: i32) {
    let s = &mut *(ctx as *mut Script);
    s.done_calls += 1;
    s.status = status;
}

unsafe fn reset() {
    TABLE = [EMPTY; JOBS];
    NEXT_ID = 0;
    NEXT_SEQ = 0;
    FLIGHT_STATE = FLIGHT_NONE;
    FLIGHT_CANCEL = 0;
    TEST_WORKER = true;
    TEST_STOCK_DECLARED.get().set(!MODE_IO);
    EXECUTOR.get().set(Executor::Unset);
    UNAVAILABLE_LOGGED.get().set(false);
    TEST_SUBMITS = 0;
    crate::io::test_reset();
    ORDER_N = 0;
}

/// One UI pass, then the worker runs what the pass submitted.
unsafe fn pump() {
    test_pump();
}

fn ptr(s: &mut Script) -> *mut u8 {
    s as *mut Script as *mut u8
}

unsafe fn full_queue_is_busy_and_null_step_is_refused() {
    {
        reset();
        let mut s = script(1, 0);
        let mut n = 0;
        while n < JOBS {
            assert!(post(0, Some(step), Some(done), ptr(&mut s)) > 0);
            n += 1;
        }
        assert_eq!(post(0, Some(step), Some(done), ptr(&mut s)), E_BUSY);
        assert_eq!(post(0, None, Some(done), ptr(&mut s)), E_CONTRACT);
    }
}

unsafe fn more_twice_then_done_once() {
    {
        reset();
        let mut s = script(1, 2);
        assert!(post(0, Some(step), Some(done), ptr(&mut s)) > 0);
        pump();
        pump();
        pump();
        assert_eq!(s.calls, 3);
        assert_eq!(s.done_calls, 0);
        tick();
        assert_eq!(s.done_calls, 1);
        assert_eq!(s.status, 0);
        tick();
        assert_eq!(s.done_calls, 1);
        // the stock worker is submitted again by every UI pass; a flight on the I/O task has no company, so it stays on its one slot
        assert_eq!(
            if MODE_IO {
                crate::io::TEST_POSTS
            } else {
                TEST_SUBMITS
            },
            if MODE_IO { 1 } else { 3 }
        );
    }
}

unsafe fn error_result_is_the_status() {
    {
        reset();
        let mut s = script(1, 0);
        s.end = -5;
        post(0, Some(step), Some(done), ptr(&mut s));
        pump();
        tick();
        assert_eq!((s.done_calls, s.status), (1, -5));
    }
}

unsafe fn two_more_jobs_alternate() {
    {
        reset();
        let mut a = script(1, 100);
        let mut b = script(2, 100);
        post(0, Some(step), Some(done), ptr(&mut a));
        post(0, Some(step), Some(done), ptr(&mut b));
        let mut n = 0;
        while n < 4 {
            pump();
            n += 1;
        }
        assert_eq!(&ORDER[..4], &[1, 2, 1, 2]);
    }
}

unsafe fn cancel_queued_calls_done_once() {
    {
        reset();
        let mut a = script(1, 100);
        let mut b = script(2, 0);
        post(3, Some(step), Some(done), ptr(&mut a));
        let id = post(3, Some(step), Some(done), ptr(&mut b));
        tick(); // a is in flight, b waits
        assert_eq!(cancel(4, id as u32), E_NOT_FOUND);
        assert_eq!(cancel(3, 0x7000), E_NOT_FOUND);
        assert_eq!(cancel(3, id as u32), OK);
        assert_eq!(b.done_calls, 0);
        tick();
        assert_eq!((b.done_calls, b.status, b.calls), (1, JOB_E_CANCELLED, 0));
        tick();
        assert_eq!(b.done_calls, 1);
    }
}

unsafe fn cancel_running_stops_after_the_current_step() {
    {
        reset();
        let mut a = script(1, 100);
        let id = post(0, Some(step), Some(done), ptr(&mut a));
        tick();
        assert_eq!(cancel(0, id as u32), OK);
        test_run_flight();
        assert_eq!(a.calls, 1);
        tick();
        assert_eq!((a.done_calls, a.status), (1, JOB_E_CANCELLED));
        tick();
        assert_eq!(a.calls, 1);
    }
}

unsafe fn retire_drops_queued_and_waits_for_the_flight() {
    {
        reset();
        let mut a = script(1, 100);
        let mut b = script(2, 0);
        let mut c = script(3, 0);
        post(3, Some(step), Some(done), ptr(&mut a)); // owner 3 = record 2
        post(3, Some(step), Some(done), ptr(&mut b));
        post(5, Some(step), Some(done), ptr(&mut c));
        tick(); // a is in flight
        assert!(!retire(2));
        test_run_flight();
        tick();
        assert_eq!((a.done_calls, b.done_calls, b.calls), (0, 0, 0));
        assert!(retire(2));
        pump();
        tick();
        assert_eq!((c.done_calls, c.status), (1, 0));
    }
}

/// Run `body` once per executor, with the lock held: the queue's contract is the same on both.
unsafe fn on(io: bool, body: unsafe fn()) {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    MODE_IO = io;
    body();
    MODE_IO = false;
}

macro_rules! both {
    ($($name:ident),* $(,)?) => {
        mod stock {
            $( #[test] fn $name() { unsafe { super::on(false, super::$name) } } )*
        }
        mod io_task {
            $( #[test] fn $name() { unsafe { super::on(true, super::$name) } } )*
        }
    };
}

both!(
    full_queue_is_busy_and_null_step_is_refused,
    more_twice_then_done_once,
    error_result_is_the_status,
    two_more_jobs_alternate,
    cancel_queued_calls_done_once,
    cancel_running_stops_after_the_current_step,
    retire_drops_queued_and_waits_for_the_flight,
    a_store_job_is_not_held_back_by_a_long_job,
);

unsafe extern "C" fn io_step(ctx: *mut u8) -> i32 {
    let s = &mut *(ctx as *mut Script);
    s.calls += 1;
    if s.calls <= s.more {
        crate::io::IO_MORE
    } else {
        0
    }
}

/// A job of the other user of the executor (the project store's jobs run on the I/O task) gets a step in every round of a long job's flight: the flight is one slot and one
/// budget at a time, never the whole job.
unsafe fn a_store_job_is_not_held_back_by_a_long_job() {
    reset();
    let mut long = script(1, 1000);
    let mut save = script(2, 2);
    post(0, Some(step), Some(done), ptr(&mut long));
    if MODE_IO {
        assert!(crate::io::post(0, Some(io_step), None, ptr(&mut save)) > 0);
    }
    pump();
    assert_eq!(long.calls, 1);
    if MODE_IO {
        assert_eq!(
            save.calls, 1,
            "the store job had its step in the round of the flight's budget"
        );
        pump();
        pump();
        assert_eq!(
            (long.calls, save.calls),
            (3, 3),
            "the store job ran to its end while the long job went on"
        );
    }
}

/// On the I/O task a flight with no other job of the queue goes on by itself: no UI pass lies between two budgets.
unsafe fn a_flight_with_no_company_needs_no_ui_pass() {
    reset();
    let mut long = script(1, 4);
    post(0, Some(step), Some(done), ptr(&mut long));
    tick();
    for _ in 0..5 {
        test_run_flight();
    }
    assert_eq!(long.calls, 5, "five budgets with no UI pass between them");
    assert_eq!(crate::io::TEST_POSTS, 1, "one slot for the whole job");
    tick();
    assert_eq!((long.done_calls, long.status), (1, 0));
}

/// A job that waits in the queue gets its turn at the next budget of a long job: the flight lands and the UI pass requeues it.
unsafe fn a_queued_job_ends_the_flight_at_its_budget() {
    reset();
    let mut long = script(1, 1000);
    let mut other = script(2, 0);
    post(0, Some(step), Some(done), ptr(&mut long));
    tick();
    test_run_flight();
    test_run_flight();
    assert_eq!(long.calls, 2);
    post(0, Some(step), Some(done), ptr(&mut other));
    test_run_flight();
    assert_eq!(
        long.calls, 3,
        "the third budget is its last while the other job waits"
    );
    tick();
    test_run_flight();
    tick();
    assert_eq!((other.calls, other.done_calls), (1, 1));
    assert_eq!(long.done_calls, 0);
}

#[test]
fn a_flight_with_no_company_needs_no_ui_pass_on_the_io_task() {
    unsafe { on(true, a_flight_with_no_company_needs_no_ui_pass) }
}

#[test]
fn a_queued_job_ends_the_flight_at_its_budget_on_the_io_task() {
    unsafe { on(true, a_queued_job_ends_the_flight_at_its_budget) }
}

#[test]
fn the_port_declaration_chooses_the_executor() {
    assert_eq!(Executor::choose(true), Executor::Stock);
    assert_eq!(Executor::choose(false), Executor::Io);
}

#[test]
fn absent_stock_worker_object_keeps_the_job_queued() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        TEST_WORKER = false;
        let mut a = script(1, 0);
        post(0, Some(step), Some(done), ptr(&mut a));
        tick();
        assert_eq!((a.done_calls, a.calls, TEST_SUBMITS), (0, 0, 0));
        TEST_WORKER = true;
        pump();
        tick();
        assert_eq!((a.done_calls, a.status, a.calls), (1, 0, 1));
    }
}

#[test]
fn full_io_table_keeps_the_job_queued_until_a_slot_frees() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        MODE_IO = true;
        reset();
        let mut fill = script(9, 0);
        let mut n = 0;
        while n < 8 {
            assert!(crate::io::post(0, Some(io_step), None, ptr(&mut fill)) > 0);
            n += 1;
        }
        let mut a = script(1, 0);
        post(0, Some(step), Some(done), ptr(&mut a));
        tick();
        assert_eq!((a.done_calls, a.calls, FLIGHT_STATE), (0, 0, FLIGHT_NONE));
        crate::io::test_drain();
        crate::io::tick();
        pump();
        tick();
        assert_eq!((a.done_calls, a.status, a.calls), (1, 0, 1));
        MODE_IO = false;
    }
}

#[test]
fn a_refused_io_task_ends_the_job_with_its_own_status_and_logs_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        MODE_IO = true;
        reset();
        crate::io::TEST_REFUSE = true;
        let mut a = script(1, 0);
        let mut b = script(2, 0);
        post(0, Some(step), Some(done), ptr(&mut a));
        post(0, Some(step), Some(done), ptr(&mut b));
        tick();
        tick();
        assert_eq!((a.done_calls, a.status, a.calls), (1, E_NO_EXECUTOR, 0));
        assert_eq!((b.done_calls, b.status), (1, E_NO_EXECUTOR));
        assert_ne!(a.status, E_READ);
        assert_eq!(FLIGHT_STATE, FLIGHT_NONE);
        assert!(UNAVAILABLE_LOGGED.get().get());
        crate::io::TEST_REFUSE = false;
        MODE_IO = false;
    }
}
