use super::*;
use crate::builder::tests::TURN;
use crate::device_tracks::DeviceTracks;
use core::cell::RefCell;
use dkrt_sdk::proto::E_STATE;
use dkrt_sdk::{E_CLAIMED, E_CONTEXT, E_CONTRACT, E_RANGE};
use dkrt_svc_rt::dkrt_abi::provider::{Provider, Status};
use dkrt_svc_sequencer::pattern_fields::TrackFields;
use dkrt_svc_sequencer::{StepSet, TrackTrigs, TracksFacet};
use dkrt_test_support::FakeCore;
use std::mem::MaybeUninit;

/// A pattern of 16 steps on every track, with trigs on steps 2 (muted) and 9 of track 1 and a log of the setter calls.
struct Pattern;

std::thread_local! {
    static CALLS: RefCell<Vec<(u32, u32, &'static str)>> = const { RefCell::new(Vec::new()) };
}

impl PatternFields for Pattern {
    fn read(_track: u32) -> Result<TrackFields, Status> {
        Ok(TrackFields {
            mode: 0,
            pattern_length: 16,
            track_length: 0,
            step_list: 0,
        })
    }
}

impl PatternTrigs for Pattern {
    type Target = u32;
    fn read(_track: u32) -> Result<TrackTrigs, Status> {
        Ok(TrackTrigs::new(
            StepSet::default().with(2).with(9),
            StepSet::default().with(2),
        ))
    }
    fn target(track: u32) -> Result<(u32, TrackTrigs), Status> {
        Ok((track, <Pattern as PatternTrigs>::read(track)?))
    }
    fn set(track: u32, step: u32) {
        CALLS.with(|c| c.borrow_mut().push((track, step, "set")));
    }
    fn clear(track: u32, step: u32) {
        CALLS.with(|c| c.borrow_mut().push((track, step, "clear")));
    }
    fn mute(track: u32, step: u32) {
        CALLS.with(|c| c.borrow_mut().push((track, step, "mute")));
    }
}

fn calls() -> Vec<(u32, u32, &'static str)> {
    CALLS.with(|c| c.borrow().clone())
}

/// Module 1 runs, has opened the service and owns track 1: its handle.
fn owner_of_track_1(core: &FakeCore) -> (Sequencer, *mut u8) {
    CALLS.with(|c| c.borrow_mut().clear());
    let mut slot = MaybeUninit::uninit();
    Sequencer::start_in(core, &mut slot).expect("start");
    // SAFETY: start_in wrote it
    let mut s = unsafe { slot.assume_init() };
    core.running.set(1);
    core.source.set(1);
    let mut seq: *mut u8 = core::ptr::null_mut();
    // SAFETY: the context is only compared; `seq` is writable
    assert_eq!(
        unsafe { open_call(&mut s, core, core::ptr::null(), &mut seq) },
        0
    );
    s.shape_claim(core, 1, 1 << 1).unwrap();
    (s, seq)
}

fn masks(set: &[u32], clear: &[u32], mute: &[u32]) -> [u8; EDIT_BYTES] {
    let mut bytes = [0u8; EDIT_BYTES];
    for (at, steps) in [set, clear, mute].into_iter().enumerate() {
        for &step in steps {
            bytes[at * MASK_BYTES + (step / 8) as usize] |= 1 << (step % 8);
        }
    }
    bytes
}

fn edit(s: &mut Sequencer, core: &FakeCore, handle: *mut u8, track: u32, bytes: *const u8) -> i32 {
    // SAFETY: `bytes` is null or a live 48-byte array
    unsafe { edit_trigs_call::<_, Pattern, Pattern>(s, core, handle, track, bytes) }
}

#[test]
fn the_masks_of_the_struct_are_set_then_clear_then_mute_and_the_owners_edit_is_made() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let (mut s, handle) = owner_of_track_1(&core);
    let bytes = masks(&[7], &[9], &[2, 3]);
    // 2 is muted already and 3 has no trig: only the set and the clear change anything
    assert_eq!(edit(&mut s, &core, handle, 1, bytes.as_ptr()), 0);
    assert_eq!(calls(), [(1, 7, "set"), (1, 9, "clear")]);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_null_edit_or_a_step_in_two_masks_is_refused_and_changes_nothing() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let (mut s, handle) = owner_of_track_1(&core);
    assert_eq!(edit(&mut s, &core, handle, 1, core::ptr::null()), E_FORMAT);
    let both = masks(&[7], &[7], &[]);
    assert_eq!(edit(&mut s, &core, handle, 1, both.as_ptr()), E_FORMAT);
    assert_eq!(calls(), []);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn the_edit_names_a_handle_of_the_running_module_a_track_it_owns_and_a_track_the_device_has() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let (mut s, handle) = owner_of_track_1(&core);
    let bytes = masks(&[7], &[], &[]);
    assert_eq!(
        edit(&mut s, &core, handle, 3, bytes.as_ptr()),
        E_CLAIMED,
        "a track nobody owns"
    );
    assert_eq!(
        edit(&mut s, &core, handle, DeviceTracks::count(), bytes.as_ptr()),
        E_RANGE
    );
    assert_eq!(
        edit(&mut s, &core, 9 as *const u8 as *mut u8, 1, bytes.as_ptr()),
        E_CONTEXT,
        "another module's handle"
    );
    assert_eq!(
        edit(&mut s, &core, core::ptr::null_mut(), 1, bytes.as_ptr()),
        E_CONTRACT,
        "no handle"
    );
    let past = masks(&[16], &[], &[]);
    assert_eq!(
        edit(&mut s, &core, handle, 1, past.as_ptr()),
        E_RANGE,
        "a step past the length of 16"
    );
    assert_eq!(calls(), []);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn the_read_writes_the_trig_mask_then_the_muted_mask_for_any_open_handle() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let (s, handle) = owner_of_track_1(&core);
    let mut out = [0xaau8; STATE_BYTES];
    // SAFETY: `out` is 32 writable bytes
    unsafe {
        assert_eq!(
            trigs_call::<Pattern, Pattern>(&s, handle, 1, out.as_mut_ptr()),
            0
        );
        assert_eq!(out[..MASK_BYTES], masks(&[2, 9], &[], &[])[..MASK_BYTES]);
        assert_eq!(out[MASK_BYTES..], masks(&[2], &[], &[])[..MASK_BYTES]);
        // a module that does not own the track reads too
        assert_eq!(
            trigs_call::<Pattern, Pattern>(&s, 7 as *const u8, 0, out.as_mut_ptr()),
            0
        );
        assert_eq!(
            trigs_call::<Pattern, Pattern>(&s, handle, DeviceTracks::count(), out.as_mut_ptr()),
            E_RANGE
        );
        assert_eq!(
            trigs_call::<Pattern, Pattern>(&s, handle, 1, core::ptr::null_mut()),
            E_CONTRACT
        );
        assert_eq!(
            trigs_call::<Pattern, Pattern>(&s, core::ptr::null(), 1, out.as_mut_ptr()),
            E_CONTRACT
        );
    }
}

struct Running;

impl Transport for Running {
    fn stopped() -> bool {
        false
    }
}

fn freeze(s: &mut Sequencer, core: &FakeCore, handle: *mut u8, track: u32) -> i32 {
    freeze_rests_call::<_, Pattern, Pattern, Running>(s, core, handle, track)
}

#[test]
fn the_freeze_names_a_handle_of_the_running_module_and_a_track_it_owns_with_a_mask() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::on_device(DeviceTracks::device_id());
    let (mut s, handle) = owner_of_track_1(&core);
    assert_eq!(freeze(&mut s, &core, handle, 1), E_STATE, "no mask");
    assert_eq!(freeze(&mut s, &core, handle, 3), E_CLAIMED, "not owned");
    assert_eq!(
        freeze(&mut s, &core, handle, DeviceTracks::count()),
        E_RANGE
    );
    assert_eq!(
        freeze(&mut s, &core, 9 as *const u8 as *mut u8, 1),
        E_CONTEXT,
        "another module's handle"
    );
    assert_eq!(freeze(&mut s, &core, core::ptr::null_mut(), 1), E_CONTRACT);
    assert_eq!(calls(), []);
    Provider::<FakeCore>::stop(&mut s, &core);
}
