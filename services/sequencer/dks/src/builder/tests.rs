use super::*;
use crate::device_tracks::DeviceTracks;
use dkrt_sdk::{E_CLAIMED, E_DECL_FULL, E_RANGE};
use dkrt_svc_rt::dkrt_abi::provider::{ConsumerId, Provider};
use dkrt_svc_sequencer::skip_claims::HOLDERS;
use dkrt_svc_sequencer::{Silence, StepMasks, TracksFacet};
use dkrt_test_support::FakeCore;
use std::mem::MaybeUninit;
use std::sync::Mutex;

/// The silence mask, the step masks and the owner are statics per process: the tests of this file take turns (the host contract binary does not compile them: feature `as-service-file`).
pub(crate) static TURN: Mutex<()> = Mutex::new(());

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
    let core = FakeCore::on_device(DeviceTracks::device_id());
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
    let core = FakeCore::on_device(DeviceTracks::device_id());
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
    let core = FakeCore::on_device(DeviceTracks::device_id());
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
    let core = FakeCore::on_device(DeviceTracks::device_id());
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
    let core = FakeCore::on_device(DeviceTracks::device_id());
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

unsafe extern "C" fn heard(_arg: *mut u8, _event: u32) {}

#[test]
fn the_shaping_calls_belong_to_the_module_of_the_handle() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let mut s = started(&core);
    let first = open_as(&mut s, &core, 1);
    let second = open_as(&mut s, &core, 2);
    let mut mask = [0u8; 16];
    mask[0] = 1;
    run_as(&core, 1);
    assert_eq!(shape_claim_call(&mut s, &core, first, 0b10), 0);
    // SAFETY: `mask` is 16 bytes
    unsafe {
        assert_eq!(
            shape_mask_call(&mut s, &core, first, 1, 5, mask.as_ptr()),
            0
        );
        assert_eq!(
            shape_mask_call(&mut s, &core, first, 1, 5, core::ptr::null()),
            E_FORMAT
        );
        assert_eq!(
            shape_mask_call(&mut s, &core, first, 16, 5, mask.as_ptr()),
            E_RANGE
        );
    }
    assert!(StepMasks::admits(&core, 1, 0, 5));
    assert!(
        !StepMasks::admits(&core, 1, 1, 5),
        "the published mask is in force"
    );
    assert_eq!(
        shape_claim_call(&mut s, &core, second, 0b10),
        E_CONTEXT,
        "module 2 does not run"
    );
    run_as(&core, 2);
    assert_eq!(shape_claim_call(&mut s, &core, second, 0b10), E_CLAIMED);
    // SAFETY: `mask` is 16 bytes
    assert_eq!(
        unsafe { shape_mask_call(&mut s, &core, second, 1, 6, mask.as_ptr()) },
        E_CLAIMED
    );
    let mut owner = 99u32;
    // SAFETY: `owner` is writable
    unsafe {
        assert_eq!(track_owner_call(&s, &core, second, 1, &mut owner), 0);
        assert_eq!(owner, 1, "module 2 sees who owns the track");
        assert_eq!(track_owner_call(&s, &core, second, 16, &mut owner), E_RANGE);
        assert_eq!(
            track_owner_call(&s, &core, second, 1, core::ptr::null_mut()),
            E_CONTRACT
        );
    }
    assert_eq!(
        shape_release_call(&mut s, &core, second, 1),
        0,
        "not its track: left alone"
    );
    assert!(!StepMasks::admits(&core, 1, 1, 5));
    run_as(&core, 1);
    assert_eq!(shape_release_call(&mut s, &core, first, 1), 0);
    assert!(
        StepMasks::admits(&core, 1, 1, 5),
        "released: every step plays"
    );
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn the_pass_callback_is_the_running_modules_own() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let mut s = started(&core);
    let handle = open_as(&mut s, &core, 3);
    core.load_module(3, b"test/mantra");
    assert_eq!(
        on_pass_call(&mut s, &core, handle, None, core::ptr::null_mut()),
        E_FORMAT
    );
    assert_eq!(
        on_pass_call(&mut s, &core, handle, Some(heard), core::ptr::null_mut()),
        0
    );
    assert_eq!(
        on_pass_call(&mut s, &core, handle, Some(heard), core::ptr::null_mut()),
        0,
        "a second call replaces it"
    );
    run_as(&core, 4);
    assert_eq!(
        on_pass_call(&mut s, &core, handle, Some(heard), core::ptr::null_mut()),
        E_CONTEXT
    );
    Provider::<FakeCore>::stop(&mut s, &core);
}

/// The C call refuses what it can see without the firmware: a null `len`, a handle nobody was given and a track the device lacks; a host build has no pattern fields, so a valid call is not found.
#[test]
fn track_length_call_checks_its_arguments_before_it_reads_the_firmware() {
    use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND};
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let mut s = started(&core);
    let handle = open_as(&mut s, &core, 3);
    let mut len = 77u32;
    // SAFETY: `len` is writable
    unsafe {
        assert_eq!(
            track_length_call(&s, handle, 0, core::ptr::null_mut()),
            E_CONTRACT
        );
        assert_eq!(
            track_length_call(&s, core::ptr::null(), 0, &mut len),
            E_CONTRACT
        );
        assert_eq!(track_length_call(&s, handle, 16, &mut len), E_RANGE);
        assert_eq!(track_length_call(&s, handle, 0, &mut len), E_NOT_FOUND);
    }
    assert_eq!(len, 77, "untouched on an error");
}

/// The page call refuses a handle nobody was given and, with one, reports the firmware's answer: a host build has no project yet, which is `E_BUSY`, never a page.
#[test]
fn page_call_checks_the_handle_and_reports_no_project_as_busy() {
    use dkrt_sdk::{E_BUSY, E_CONTRACT};
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let mut s = started(&core);
    let handle = open_as(&mut s, &core, 3);
    assert_eq!(page_call(&s, core::ptr::null()), E_CONTRACT);
    assert_eq!(page_call(&s, handle), E_BUSY);
}

/// The position call checks what it can see before it reads the firmware: a null `step`, a handle nobody was given and a track the device lacks; a host build has no pattern fields.
#[test]
fn position_call_checks_its_arguments_before_it_reads_the_firmware() {
    use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND};
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let mut s = started(&core);
    let handle = open_as(&mut s, &core, 3);
    let mut step = 77u32;
    // SAFETY: `step` is writable
    unsafe {
        assert_eq!(
            position_call(&s, handle, 0, core::ptr::null_mut()),
            E_CONTRACT
        );
        assert_eq!(
            position_call(&s, core::ptr::null(), 0, &mut step),
            E_CONTRACT
        );
        assert_eq!(position_call(&s, handle, 16, &mut step), E_RANGE);
        assert_eq!(position_call(&s, handle, 0, &mut step), E_NOT_FOUND);
    }
    assert_eq!(step, 77, "untouched on an error");
}
