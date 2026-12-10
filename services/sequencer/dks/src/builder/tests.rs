use super::*;
use dkrt_sdk::{E_DECL_FULL, E_RANGE};
use dkrt_svc_rt::dkrt_abi::profiles::DT2;
use dkrt_svc_rt::dkrt_abi::provider::{ConsumerId, Provider};
use dkrt_svc_sequencer::Silence;
use dkrt_svc_sequencer::skip_claims::HOLDERS;
use dkrt_test_support::FakeCore;
use std::mem::MaybeUninit;
use std::sync::Mutex;

/// The silence mask is one static per process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// Module `record` (record + 1) is the one that runs now, as the module and as the source of the call.
fn run_as(core: &FakeCore, record: u8) {
    core.running.set(record);
    core.source.set(record);
}

fn started(core: &FakeCore) -> Sequencer {
    let mut slot = MaybeUninit::uninit();
    Sequencer::start_in(core, &mut slot).expect("start");
    // SAFETY: start_in wrote it
    unsafe { slot.assume_init() }
}

/// Module `record` (record + 1) runs and opens the service: its handle.
fn open_as(s: &mut Sequencer, core: &FakeCore, record: u8) -> *mut u8 {
    run_as(core, record);
    let mut seq: *mut u8 = core::ptr::null_mut();
    // SAFETY: the context is only compared; `seq` is writable
    assert_eq!(
        unsafe { open_call(s, core, core::ptr::null(), &mut seq) },
        0
    );
    seq
}

fn silenced(core: &FakeCore) -> Vec<u32> {
    (0..16).filter(|&t| !Silence::admits(core, t)).collect()
}

#[test]
fn open_gives_the_running_module_its_handle_and_skip_sets_its_claim() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DT2.id);
    let mut s = started(&core);
    let ctx = core::ptr::null();
    let mut seq: *mut u8 = core::ptr::null_mut();
    // SAFETY: the context is only compared; `seq` is writable
    unsafe {
        assert_eq!(
            open_call(&mut s, &core, ctx, &mut seq),
            E_CONTEXT,
            "no module runs"
        );
        assert!(seq.is_null(), "an error leaves the handle alone");
        run_as(&core, 3);
        assert_eq!(
            open_call(&mut s, &core, ctx, core::ptr::null_mut()),
            E_CONTRACT
        );
    }
    let handle = open_as(&mut s, &core, 3);
    assert_eq!(
        open_as(&mut s, &core, 3),
        handle,
        "the same handle every time"
    );
    assert_eq!(skip_tracks_call(&mut s, &core, handle, 0b10), 0);
    assert_eq!(silenced(&core), [1]);
    assert_eq!(skip_tracks_call(&mut s, &core, handle, 1 << 20), E_RANGE);
    assert_eq!(silenced(&core), [1], "a refused call changes nothing");
    assert_eq!(skip_tracks_call(&mut s, &core, handle, 0), 0);
    assert_eq!(silenced(&core), []);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn another_modules_handle_is_refused_and_changes_nothing() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DT2.id);
    let mut s = started(&core);
    let first = open_as(&mut s, &core, 1);
    let _second = open_as(&mut s, &core, 2);
    // module 2 runs and names module 1's handle
    assert_eq!(skip_tracks_call(&mut s, &core, first, 1), E_CONTEXT);
    run_as(&core, 0);
    assert_eq!(
        skip_tracks_call(&mut s, &core, first, 1),
        E_CONTEXT,
        "no module code runs"
    );
    assert_eq!(silenced(&core), []);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_handle_that_was_never_given_out_or_was_closed_is_refused() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DT2.id);
    let mut s = started(&core);
    run_as(&core, 5);
    assert_eq!(
        skip_tracks_call(&mut s, &core, 5 as *const u8, 1),
        E_CONTRACT,
        "never opened"
    );
    assert_eq!(
        skip_tracks_call(&mut s, &core, 300 as *const u8, 1),
        E_CONTRACT,
        "not a handle"
    );
    let handle = open_as(&mut s, &core, 5);
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(5));
    assert_eq!(
        skip_tracks_call(&mut s, &core, handle, 1),
        E_CONTRACT,
        "its module detached"
    );
    assert_eq!(silenced(&core), []);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_module_that_opens_again_with_a_full_table_gets_its_row_and_a_new_one_is_refused() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DT2.id);
    let mut s = started(&core);
    let handles: Vec<_> = (1..=HOLDERS as u8)
        .map(|r| open_as(&mut s, &core, r))
        .collect();
    run_as(&core, 1);
    let mut seq: *mut u8 = core::ptr::null_mut();
    // SAFETY: the context is only compared; `seq` is writable
    unsafe {
        assert_eq!(
            open_call(&mut s, &core, core::ptr::null(), &mut seq),
            0,
            "re-open when full"
        );
        assert_eq!(seq, handles[0]);
        run_as(&core, HOLDERS as u8 + 1);
        assert_eq!(
            open_call(&mut s, &core, core::ptr::null(), &mut seq),
            E_DECL_FULL
        );
    }
    assert_eq!(seq, handles[0], "a refusal leaves the handle alone");
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_module_that_opens_after_its_detach_starts_with_no_tracks_skipped() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DT2.id);
    let mut s = started(&core);
    let handle = open_as(&mut s, &core, 4);
    assert_eq!(skip_tracks_call(&mut s, &core, handle, 0b1001), 0);
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(4));
    assert_eq!(silenced(&core), []);
    let again = open_as(&mut s, &core, 4);
    assert_eq!(silenced(&core), [], "the new row has no old mask");
    assert_eq!(skip_tracks_call(&mut s, &core, again, 0b10), 0);
    assert_eq!(silenced(&core), [1]);
    Provider::<FakeCore>::stop(&mut s, &core);
}
