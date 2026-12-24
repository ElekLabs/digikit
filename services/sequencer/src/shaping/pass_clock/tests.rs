use super::*;
use crate::firmware::pass_counters::fake::FakePasses;
use crate::shaping::track_shaping::TrackShaping;
use crate::trig_state::TrigState;
use dkrt_test_support::FakeCore;
use std::vec::Vec;

/// What the module's callback heard, in order: (track, pass).
type Heard = Vec<(u32, u32)>;

unsafe extern "C" fn listen(arg: *mut u8, event: u32) {
    (*(arg as *mut Heard)).push((event & 0xf, event >> 4));
}

fn module_with_callback(state: &TrigState, core: &FakeCore, owner: u8, heard: &mut Heard) {
    core.load_module(owner, b"test/mantra");
    // SAFETY: `listen` is a test function and `heard` outlives the calls
    let call =
        unsafe { ModuleCallback::of(core, owner, listen, heard as *mut Heard as *mut u8) }.unwrap();
    state.clock().register(core, owner, call).unwrap();
}

fn poll(state: &TrigState, core: &FakeCore) {
    TrackShaping::new(state.owners(), state.masks(), state.clock()).poll::<_, FakePasses>(core);
}

#[test]
fn the_owner_hears_a_track_once_when_seen_and_once_for_each_wrap() {
    let core = FakeCore::new();
    let state = TrigState::new();
    let mut heard = Heard::new();
    module_with_callback(&state, &core, 1, &mut heard);
    state.owners().claim(&core, 1, 1 << 2).unwrap();
    FakePasses::set(2, 7);
    poll(&state, &core);
    poll(&state, &core);
    assert_eq!(
        heard,
        [(2, 7)],
        "first seen once, no repeat while the counter stands"
    );
    FakePasses::set(2, 8);
    poll(&state, &core);
    FakePasses::set(2, 12);
    poll(&state, &core);
    assert_eq!(
        heard,
        [(2, 7), (2, 8), (2, 12)],
        "a counter that jumped is one call with the pass now"
    );
}

#[test]
fn a_track_the_module_does_not_own_is_never_reported() {
    let core = FakeCore::new();
    let state = TrigState::new();
    let mut heard = Heard::new();
    module_with_callback(&state, &core, 1, &mut heard);
    state.owners().claim(&core, 2, 1 << 0).unwrap();
    state.owners().claim(&core, 1, 1 << 1).unwrap();
    FakePasses::set(0, 3);
    FakePasses::set(1, 4);
    poll(&state, &core);
    assert_eq!(
        heard,
        [(1, 4)],
        "track 0 belongs to a module with no callback"
    );
}

#[test]
fn a_released_track_is_told_again_to_its_next_owner_and_a_forgotten_module_is_not_called() {
    let core = FakeCore::new();
    let state = TrigState::new();
    let mut heard = Heard::new();
    module_with_callback(&state, &core, 1, &mut heard);
    state.owners().claim(&core, 1, 1).unwrap();
    FakePasses::set(0, 5);
    poll(&state, &core);
    state.owners().release_track(&core, 1, 0);
    state.clock().restart(&core, 0);
    state.owners().claim(&core, 1, 1).unwrap();
    poll(&state, &core);
    assert_eq!(heard, [(0, 5), (0, 5)], "the new claim starts over");
    state.clock().forget(&core, 1);
    FakePasses::set(0, 6);
    poll(&state, &core);
    assert_eq!(heard.len(), 2);
}

#[test]
fn a_module_that_unloaded_is_not_called() {
    let core = FakeCore::new();
    let state = TrigState::new();
    let mut heard = Heard::new();
    module_with_callback(&state, &core, 1, &mut heard);
    state.owners().claim(&core, 1, 1).unwrap();
    core.unload_module(1);
    poll(&state, &core);
    assert!(
        heard.is_empty(),
        "the core refuses a callback whose module is gone"
    );
}

#[test]
fn only_so_many_modules_hold_a_callback() {
    let core = FakeCore::new();
    let mut t = Table::new();
    let mut hold = |owner: u8| {
        core.load_module(owner, b"test/mod");
        // SAFETY: `listen` is a test function and the argument is never used
        let call =
            unsafe { ModuleCallback::of(&core, owner, listen, core::ptr::null_mut()) }.unwrap();
        t.register(owner, call)
    };
    for owner in 1..=CALLBACKS as u8 {
        hold(owner).unwrap();
    }
    assert_eq!(hold(CALLBACKS as u8 + 1), Err(E_DECL_FULL));
    hold(1).expect("a module that holds one replaces it");
}

#[test]
fn a_late_count_that_rose_is_noticed_once_for_its_track() {
    let mut t = Table::new();
    let mut out = [None; TRACKS];
    let mut now = [0; TRACKS];
    t.late_rose(&now, &mut out);
    assert_eq!(out, [None; TRACKS], "nothing late");
    now[3] = 2;
    t.late_rose(&now, &mut out);
    assert_eq!(out[3], Some(2));
    assert_eq!(out.iter().flatten().count(), 1);
    out = [None; TRACKS];
    t.late_rose(&now, &mut out);
    assert_eq!(out, [None; TRACKS], "the same count is not told again");
}

#[test]
fn a_mask_that_came_late_is_logged_with_its_track_and_owner() {
    let core = FakeCore::new();
    let state = TrigState::new();
    core.load_module(1, b"test/mantra");
    state.owners().claim(&core, 1, 1 << 4).unwrap();
    state.masks().publish(&core, 4, 2, [0; 16], 0);
    assert!(
        state.masks().admits(&core, 4, 0, 3),
        "pass 3 began before the mask for pass 2"
    );
    poll(&state, &core);
    poll(&state, &core);
    let late: std::vec::Vec<_> = core
        .calls()
        .into_iter()
        .filter_map(|c| match c {
            dkrt_test_support::ServiceCall::Log { kind, args, .. }
                if kind == dkrt_sdk::logk::SEQ_MASK_LATE =>
            {
                Some(args)
            }
            _ => None,
        })
        .collect();
    assert_eq!(late.len(), 1, "once, however often it polls");
    assert_eq!(late[0][..3], [4, 1, u32::from_be_bytes(*b"test")]);
}
