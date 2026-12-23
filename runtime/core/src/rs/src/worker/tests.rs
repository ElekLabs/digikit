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
    TEST_SUBMITS = 0;
    ORDER_N = 0;
}

/// One UI pass, then the worker runs what the pass submitted.
unsafe fn pump() {
    tick();
    if FLIGHT_STATE == FLIGHT_RUN {
        run_flight();
    }
}

fn ptr(s: &mut Script) -> *mut u8 {
    s as *mut Script as *mut u8
}

#[test]
fn full_queue_is_busy_and_null_step_is_refused() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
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

#[test]
fn more_twice_then_done_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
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
        assert_eq!(TEST_SUBMITS, 3);
    }
}

#[test]
fn error_result_is_the_status() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut s = script(1, 0);
        s.end = -5;
        post(0, Some(step), Some(done), ptr(&mut s));
        pump();
        tick();
        assert_eq!((s.done_calls, s.status), (1, -5));
    }
}

#[test]
fn two_more_jobs_alternate() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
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

#[test]
fn cancel_queued_calls_done_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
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

#[test]
fn cancel_running_stops_after_the_current_step() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 100);
        let id = post(0, Some(step), Some(done), ptr(&mut a));
        tick();
        assert_eq!(cancel(0, id as u32), OK);
        run_flight();
        assert_eq!(a.calls, 1);
        tick();
        assert_eq!((a.done_calls, a.status), (1, JOB_E_CANCELLED));
        tick();
        assert_eq!(a.calls, 1);
    }
}

#[test]
fn retire_drops_queued_and_waits_for_the_flight() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 100);
        let mut b = script(2, 0);
        let mut c = script(3, 0);
        post(3, Some(step), Some(done), ptr(&mut a)); // owner 3 = record 2
        post(3, Some(step), Some(done), ptr(&mut b));
        post(5, Some(step), Some(done), ptr(&mut c));
        tick(); // a is in flight
        assert!(!retire(2));
        run_flight();
        tick();
        assert_eq!((a.done_calls, b.done_calls, b.calls), (0, 0, 0));
        assert!(retire(2));
        pump();
        tick();
        assert_eq!((c.done_calls, c.status), (1, 0));
    }
}

#[test]
fn missing_worker_finishes_with_an_error() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        TEST_WORKER = false;
        let mut a = script(1, 0);
        post(0, Some(step), Some(done), ptr(&mut a));
        tick();
        assert_eq!((a.done_calls, a.status, a.calls), (1, E_READ, 0));
        assert_eq!(TEST_SUBMITS, 0);
        assert_eq!(FLIGHT_STATE, FLIGHT_NONE);
    }
}
