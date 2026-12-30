use super::*;
use crate::test_lock::LOCK;
use dkrt_sdk::proto::E_STATE;

struct Script {
    tag: u32,
    calls: u32,
    /// Steps that return `IO_MORE` before the job finishes with `end`.
    more: u32,
    end: i32,
    /// What the step returns after `more` steps instead of `end`, when not 0 (`IO_WAIT`: sleeps until a wake, then ends).
    wait_after: bool,
    owner_seen: Option<u8>,
    /// The step meets a busy store (`note_busy`) in its first call.
    busy_first: bool,
    /// The step asks the loader to retire this record (an unload while the step runs) and notes the answer.
    retire_rec: Option<usize>,
    retire_seen: Option<bool>,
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
        wait_after: false,
        owner_seen: None,
        busy_first: false,
        retire_rec: None,
        retire_seen: None,
        done_calls: 0,
        status: 99,
    }
}

unsafe extern "C" fn step(ctx: *mut u8) -> i32 {
    let s = &mut *(ctx as *mut Script);
    s.calls += 1;
    ORDER[ORDER_N] = s.tag;
    ORDER_N += 1;
    s.owner_seen = step_owner();
    if s.busy_first && s.calls == 1 {
        note_busy();
    }
    if let Some(rec) = s.retire_rec {
        s.retire_seen = Some(crate::package::loader::retire_sdk(rec));
    }
    if s.calls <= s.more {
        IO_MORE
    } else if s.wait_after && s.calls == s.more + 1 {
        IO_WAIT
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
    STEP_ID = 0;
    TASK_UP = 0;
    TEST_REFUSE = false;
    TEST_CREATES = 0;
    TEST_POSTS = 0;
    TEST_PAUSES = 0;
    TEST_CURRENT = io_tcb();
    STEP_BUSY = false;
    ORDER_N = 0;
}

fn ptr(s: &mut Script) -> *mut u8 {
    s as *mut Script as *mut u8
}

#[test]
fn full_table_is_busy_null_step_is_refused_and_the_task_is_made_once() {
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
        assert_eq!((TEST_CREATES, TEST_POSTS), (1, JOBS as u32));
    }
}

#[test]
fn a_refused_task_leaves_no_job() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        TEST_REFUSE = true;
        let mut s = script(1, 0);
        assert_eq!(post(0, Some(step), Some(done), ptr(&mut s)), E_NOT_FOUND);
        assert_eq!(TABLE[0].state, FREE);
        TEST_REFUSE = false;
        assert!(post(0, Some(step), Some(done), ptr(&mut s)) > 0);
    }
}

#[test]
fn more_twice_then_done_once_and_the_step_knows_its_owner() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut s = script(1, 2);
        assert!(post(3, Some(step), Some(done), ptr(&mut s)) > 0);
        assert_eq!(step_owner(), None);
        drain();
        assert_eq!((s.calls, s.done_calls, s.owner_seen), (3, 0, Some(3)));
        assert_eq!(step_owner(), None);
        tick();
        assert_eq!((s.done_calls, s.status), (1, 0));
        tick();
        assert_eq!(s.done_calls, 1);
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
        drain();
        tick();
        assert_eq!((s.done_calls, s.status), (1, -5));
    }
}

#[test]
fn jobs_take_turns() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 2);
        let mut b = script(2, 2);
        post(0, Some(step), Some(done), ptr(&mut a));
        post(0, Some(step), Some(done), ptr(&mut b));
        drain();
        assert_eq!(&ORDER[..6], &[1, 2, 1, 2, 1, 2]);
    }
}

#[test]
fn a_waiting_job_sleeps_until_the_wake_and_a_wake_before_the_wait_is_not_lost() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 0);
        a.wait_after = true;
        let ida = post(0, Some(step), Some(done), ptr(&mut a));
        drain();
        assert_eq!(a.calls, 1);
        assert_eq!(TABLE[0].state, WAIT);
        drain();
        assert_eq!(a.calls, 1, "it sleeps");
        let posts = TEST_POSTS;
        wake(ida);
        assert_eq!(TEST_POSTS, posts + 1, "a wake posts the semaphore");
        wake(ida + 100);
        assert_eq!(TEST_POSTS, posts + 1, "an unknown id is ignored");
        drain();
        assert_eq!(a.calls, 2);
        tick();
        assert_eq!(a.done_calls, 1);
        // a wake that comes while the job has not run yet is kept for its wait
        let mut b = script(2, 0);
        b.wait_after = true;
        let idb = post(0, Some(step), Some(done), ptr(&mut b));
        wake(idb);
        drain();
        assert_eq!(b.calls, 2, "the early wake kept it awake");
    }
}

#[test]
fn cancel_a_sleeping_job_calls_done_once_and_a_running_one_stops_after_its_step() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 0);
        a.wait_after = true;
        let ida = post(3, Some(step), Some(done), ptr(&mut a));
        drain();
        assert_eq!(cancel(4, ida), E_NOT_FOUND, "another owner");
        assert_eq!(cancel(3, 0x7000), E_NOT_FOUND);
        assert_eq!(cancel(3, ida), OK);
        assert_eq!(a.done_calls, 0);
        tick();
        assert_eq!((a.done_calls, a.status), (1, IO_E_CANCELLED));
        assert_eq!(cancel(3, ida), E_NOT_FOUND, "gone");
        // cancelled while its step runs: the step is the one that cancels it
        let mut b = script(2, 100);
        let idb = post(3, Some(step), Some(done), ptr(&mut b));
        TABLE[0].cancelled = true; // what `cancel` does for a running step
        let _ = idb;
        drain();
        assert_eq!(b.calls, 1);
        tick();
        assert_eq!((b.done_calls, b.status), (1, IO_E_CANCELLED));
    }
}

#[test]
fn retire_drops_the_owners_jobs_and_waits_for_the_running_step() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 0);
        a.wait_after = true;
        let mut b = script(2, 0);
        let mut c = script(3, 0);
        post(3, Some(step), Some(done), ptr(&mut a)); // owner 3 = record 2
        post(3, Some(step), Some(done), ptr(&mut b));
        post(5, Some(step), Some(done), ptr(&mut c));
        // the owner's step is running: the table says so
        TABLE[1].state = STEP;
        assert!(!retire(2));
        assert_eq!(TABLE[0].state, FREE, "the sleeping one is dropped");
        assert!(TABLE[1].cancelled && TABLE[1].quiet);
        TABLE[1].state = END; // the step returned
        assert!(retire(2));
        drain();
        tick();
        assert_eq!((a.done_calls, b.done_calls, b.calls), (0, 0, 0));
        assert_eq!((c.done_calls, c.status), (1, 0));
    }
}

/// A service file is a record after the modules: the source of its code is the owner of its job, and the record's retire drops the job.
#[test]
fn a_service_files_job_is_owned_by_its_record_and_dropped_with_it() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let rec = dkrt_abi::PROVIDER_BASE + 2;
        let mut a = script(1, 0);
        crate::dlog::set_source_for_test(rec as u8 + 1);
        assert!(
            post(
                crate::dlog::current_source(),
                Some(step),
                Some(done),
                ptr(&mut a)
            ) > 0
        );
        crate::dlog::set_source_for_test(0);
        drain();
        assert_eq!(a.owner_seen, Some(rec as u8 + 1));
        let mut b = script(2, 0);
        post(rec as u8 + 1, Some(step), Some(done), ptr(&mut b));
        assert!(retire(rec));
        drain();
        tick();
        assert_eq!(
            (b.calls, b.done_calls),
            (0, 0),
            "the retired record's waiting job is gone"
        );
        assert_eq!(a.done_calls, 0, "its finished job is dropped without done");
    }
}

#[test]
fn a_step_is_a_file_context_only_in_the_io_task() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 0);
        post(3, Some(step), Some(done), ptr(&mut a));
        TEST_CURRENT = io_tcb().wrapping_add(0x100); // the UI or MIDI task runs while the step is "running": not the step
        drain();
        assert_eq!(a.owner_seen, None);
        reset();
        let mut b = script(2, 0);
        post(3, Some(step), Some(done), ptr(&mut b));
        drain();
        assert_eq!(b.owner_seen, Some(3));
        assert_eq!(step_owner(), None, "outside a step there is no owner");
    }
}

#[test]
fn a_step_that_met_a_busy_store_sleeps_before_it_runs_again() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 2);
        a.busy_first = true;
        post(0, Some(step), Some(done), ptr(&mut a));
        drain();
        assert_eq!(
            (a.calls, TEST_PAUSES),
            (3, 1),
            "one pause: after the busy step only"
        );
        reset();
        let mut b = script(2, 5);
        post(0, Some(step), Some(done), ptr(&mut b));
        drain();
        assert_eq!(
            (b.calls, TEST_PAUSES),
            (6, 0),
            "no pause for steps that never met a busy store"
        );
    }
}

#[test]
fn a_rollback_while_a_step_runs_is_refused_until_it_has_returned() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut a = script(1, 0);
        a.retire_rec = Some(2); // owner 3
        post(3, Some(step), Some(done), ptr(&mut a));
        drain();
        assert_eq!(
            a.retire_seen,
            Some(false),
            "the loader must keep the module's memory while its step runs"
        );
        assert!(
            crate::package::loader::retire_sdk(2),
            "the step has returned (the job is cancelled): the memory may go"
        );
        tick();
        assert_eq!(a.done_calls, 0, "no done after a retire");
    }
}

#[test]
fn a_second_poster_while_the_task_is_being_made_is_busy() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        TASK_UP = 1;
        let mut a = script(1, 0);
        assert_eq!(post(0, Some(step), Some(done), ptr(&mut a)), E_BUSY);
        TASK_UP = 0;
        assert!(post(0, Some(step), Some(done), ptr(&mut a)) > 0);
        assert_eq!(TASK_UP, 2);
    }
}

struct HelperScript {
    out: [i32; 6],
    sum: u32,
    leave: bool,
    runtime_run: bool,
}

extern "C" fn add_job(ctx: *mut u8) {
    unsafe { *(ctx as *mut u32) += 1 }
}

unsafe extern "C" fn helper_step(ctx: *mut u8) -> i32 {
    let s = &mut *(ctx as *mut HelperScript);
    let job = &mut s.sum as *mut u32 as *mut u8;
    if s.runtime_run {
        s.out[0] = crate::aux::run(add_job, job); // the runtime's own run (the close hash): not the module's to collect or to start over
        s.out[1] = crate::aux::module_wait();
        s.out[2] = crate::aux::module_run(
            dkrt_abi::dev_addr::DevAddr::of_code(add_job as *const ()).get() as usize,
            job,
        );
        crate::aux::wait();
        return 0;
    }
    s.out[0] = crate::aux::module_wait(); // no run yet
    s.out[1] = crate::aux::module_run(
        dkrt_abi::dev_addr::DevAddr::of_code(add_job as *const ()).get() as usize,
        job,
    );
    s.out[2] = crate::aux::module_run(
        dkrt_abi::dev_addr::DevAddr::of_code(add_job as *const ()).get() as usize,
        job,
    ); // one at a time
    s.out[5] = crate::aux::module_run(0, job);
    if !s.leave {
        s.out[3] = crate::aux::module_wait();
        s.out[4] = crate::aux::module_wait(); // collected
    }
    0
}

fn helper_script(leave: bool, runtime_run: bool) -> HelperScript {
    HelperScript {
        out: [99; 6],
        sum: 0,
        leave,
        runtime_run,
    }
}

#[test]
fn the_helper_import_pair_runs_one_function_and_collects_it() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut h = helper_script(false, false);
        post(
            3,
            Some(helper_step),
            Some(done),
            &mut h as *mut HelperScript as *mut u8,
        );
        drain();
        assert_eq!(
            h.out,
            [E_STATE, OK, E_BUSY, OK, E_STATE, dkrt_sdk::E_CONTRACT]
        );
        assert_eq!(h.sum, 1, "the second run was refused, not queued");
    }
}

#[test]
fn a_run_the_step_leaves_uncollected_is_collected_when_it_returns() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut h = helper_script(true, false);
        post(
            3,
            Some(helper_step),
            Some(done),
            &mut h as *mut HelperScript as *mut u8,
        );
        drain();
        assert_eq!(h.out[1], OK);
        // the runtime's own use (the close read-back hash) finds the helper free, and the module has no run left to collect
        assert_eq!(
            crate::aux::run(add_job, &mut h.sum as *mut u32 as *mut u8),
            OK
        );
        assert_eq!(crate::aux::wait(), OK);
        assert_eq!(
            crate::aux::module_wait(),
            dkrt_sdk::E_CONTEXT,
            "outside a step"
        );
    }
}

#[test]
fn a_module_cannot_collect_or_start_over_the_runtimes_run() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        reset();
        let mut h = helper_script(false, true);
        post(
            3,
            Some(helper_step),
            Some(done),
            &mut h as *mut HelperScript as *mut u8,
        );
        drain();
        assert_eq!((h.out[0], h.out[1], h.out[2]), (OK, E_STATE, E_BUSY));
        let mut n = 0u32;
        assert_eq!(
            crate::aux::module_run(
                dkrt_abi::dev_addr::DevAddr::of_code(add_job as *const ()).get() as usize,
                &mut n as *mut u32 as *mut u8
            ),
            dkrt_sdk::E_CONTEXT
        );
    }
}
