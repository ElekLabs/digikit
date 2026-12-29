//! The way out of a module that has work of its own running: what can refuse is asked while its jobs are whole, and nothing is freed while a job or a command of it runs.
use super::*;
use crate::package::module_cmds::{begin_cmd, end_cmd, host_register, release_cmds};
use crate::package::reload::Change;

static DONE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

unsafe extern "C" fn step_once(_: *mut u8) -> i32 {
    0
}

unsafe extern "C" fn count_done(_: *mut u8, _: i32) {
    DONE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

fn done() -> u32 {
    DONE.load(std::sync::atomic::Ordering::Relaxed)
}

/// A job of module record 0; `running`: the worker has it.
unsafe fn post_job(running: bool) {
    crate::worker::test_reset();
    DONE.store(0, std::sync::atomic::Ordering::Relaxed);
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
