//! The way out of a module that has work of its own running: what can refuse is asked while its jobs are whole, and nothing is freed while a job or a command of it runs.
use super::*;
use crate::package::core_api::RealCore;
use crate::package::fixture_provider::Fixture;
use crate::package::module_cmds::{
    begin_cmd, end_cmd, host_register, release_cmds, test_set_in_flight,
};
use crate::package::reload::Change;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};
use dkrt_abi::provider::{DspPart, Provider};

static CLEARS: AtomicU32 = AtomicU32::new(0);
static CLEAR_FAILS: AtomicU32 = AtomicU32::new(0);
const ROWS_AT: usize = PROVIDER_BASE + 8;

/// A service with DSP rows of every module, whose next `CLEAR_FAILS` clears fail.
struct Rows;

impl Provider<RealCore> for Rows {
    fn start_in(_: &RealCore, slot: &mut core::mem::MaybeUninit<Rows>) -> Result<(), i32> {
        slot.write(Rows);
        Ok(())
    }
}

impl DspPart<RealCore> for Rows {
    fn clear(&mut self, _: &RealCore, _: usize) -> bool {
        CLEARS.fetch_add(1, SeqCst);
        CLEAR_FAILS
            .fetch_update(SeqCst, SeqCst, |n| n.checked_sub(1))
            .is_err()
    }
}

/// Module record 0 gets a range on the DSP and the rows of `Rows`.
unsafe fn dsp_rows(fails: u32) {
    CLEARS.store(0, SeqCst);
    CLEAR_FAILS.store(fails, SeqCst);
    let row = Fixture::of::<Rows>("rows").dsp::<Rows>().source();
    assert_eq!(crate::package::provider_rows::add(ROWS_AT, row, None), OK);
    dsp::col().mod_len[0] = 256;
}

unsafe fn no_dsp_rows() {
    dsp::col().mod_len[0] = 0;
    crate::package::provider_rows::remove(ROWS_AT);
}

static DONE: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" fn step_once(_: *mut u8) -> i32 {
    0
}

unsafe extern "C" fn count_done(_: *mut u8, _: i32) {
    DONE.fetch_add(1, SeqCst);
}

fn done() -> u32 {
    DONE.load(SeqCst)
}

/// A job of module record 0; `running`: the worker has it.
unsafe fn post_job(running: bool) {
    crate::worker::test_reset();
    DONE.store(0, SeqCst);
    assert!(crate::worker::post(1, Some(step_once), Some(count_done), core::ptr::null_mut()) > 0);
    if running {
        crate::worker::tick();
    }
}

unsafe fn pump() {
    for _ in 0..3 {
        crate::worker::test_pump();
    }
}

#[test]
fn a_given_up_unload_keeps_the_jobs_and_done_still_comes_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        for running in [false, true] {
            let mut l = live_a();
            let mut rt = adopt(&mut l, &[0]);
            post_job(running);
            dsp::col().mod_len[0] = 256;
            dsp::ds().phase = dsp::PH_RETAINED;
            assert_eq!(rt.unload(0), Change::Unchanged(E_BUSY), "{running}");
            dsp::ds().phase = dsp::PH_IDLE;
            dsp::col().mod_len[0] = 0;
            pump();
            assert_eq!(done(), 1, "running: {running}");
        }
        crate::worker::test_reset();
    }
}

#[test]
fn an_unload_waits_for_a_running_job_and_calls_no_done_of_the_freed_module() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        for running in [false, true] {
            let mut l = live_a();
            let mut rt = adopt(&mut l, &[0]);
            post_job(running);
            if running {
                assert_eq!(rt.unload(0), Change::Waiting, "the module is leaving");
                assert_eq!(records::module(0).used, 1);
                pump();
                rt.manager().unwrap().step();
            }
            assert_eq!(rt.unload(0), Change::Over(OK));
            pump();
            assert_eq!(
                (records::module(0).used, crate::worker::jobs_of(0), done()),
                (0, 0, 0),
                "running: {running}"
            );
        }
        crate::worker::test_reset();
    }
}

/// A DSP part that is given up takes its module down without the live job's drain.
#[test]
fn a_failed_dsp_part_frees_no_code_while_a_command_of_the_module_runs() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let mut rt = adopt(&mut l, &[0]);
        let prev = crate::dlog::enter_module(0, crate::dlog::PHASE_CALLBACK);
        assert_eq!(host_register(0x38, 1, Some(noop_cmd)), OK);
        crate::dlog::leave_module(prev);
        let (_, owner) = begin_cmd(0x38).unwrap().expect("registered");
        dsp::ds().nwait = 1;
        dsp::col().waiting[0].rec = 0;
        assert!(rt.cancel_dsp(0, E_DSP_XFER));
        assert_eq!(records::module(0).used, 1, "the handler is still inside");
        assert!(!l.m.log.iter().any(|e| matches!(e, Ev::Fini(..))));
        assert!(begin_cmd(0x38).is_err(), "a new command is refused");
        end_cmd(owner);
        rt.manager().unwrap().step();
        assert_eq!(records::module(0).used, 0);
        release_cmds(1);
    }
}

/// Another take-down that waits refuses this one before a row is cleared.
#[test]
fn an_unload_refused_for_a_pending_take_down_clears_no_dsp_row() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        booted(&mut l, 1, PATH_B);
        l.phase = Phase::Closed;
        let mut rt = adopt(&mut l, &[0, 1]);
        crate::worker::test_reset();
        assert!(crate::worker::post(2, Some(step_once), None, core::ptr::null_mut()) > 0);
        crate::worker::tick();
        assert_eq!(rt.unload(1), Change::Waiting);
        dsp_rows(0);
        assert_eq!(rt.unload(0), Change::Unchanged(E_BUSY));
        assert_eq!(CLEARS.load(SeqCst), 0);
        no_dsp_rows();
        crate::worker::test_reset();
    }
}

/// A clear that fails has cleared what it could: the module is leaving, and goes when the clear goes through.
#[test]
fn an_unload_whose_dsp_clear_has_begun_is_never_given_back() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let mut rt = adopt(&mut l, &[0]);
        dsp_rows(2);
        assert_eq!(rt.unload(0), Change::Waiting);
        assert!(!l.reload_abort(0));
        rt.manager().unwrap().step();
        assert_eq!(records::module(0).used, 0);
        no_dsp_rows();
    }
}

/// The live job has drained the module and its DSP part fails before the job's unload: the take-down drops the jobs, so the job cannot give the module back.
#[test]
fn a_dsp_part_that_fails_under_the_live_job_leaves_nothing_to_give_back() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let mut rt = adopt(&mut l, &[0]);
        let _ = l.reload_quiesce(0);
        post_job(true);
        dsp::ds().nwait = 1;
        dsp::col().waiting[0].rec = 0;
        assert!(rt.cancel_dsp(0, E_DSP_XFER));
        assert!(!l.reload_abort(0), "the jobs are dropped");
        assert_eq!(crate::package::entry::tick_of(0), 0);
        pump();
        rt.manager().unwrap().step();
        assert_eq!((records::module(0).used, done()), (0, 0));
        crate::worker::test_reset();
    }
}

#[test]
fn a_refused_load_keeps_its_block_while_a_command_of_the_file_runs() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        l.r.add_result = E_NO_REGISTRY;
        test_set_in_flight(1, 1);
        assert_eq!(l.load(PATH.as_ptr()), E_BUSY);
        assert_eq!(l.m.live.len(), 1);
        test_set_in_flight(1, 0);
    }
}
