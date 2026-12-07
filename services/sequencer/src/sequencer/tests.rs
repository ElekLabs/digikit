use super::*;
use crate::track_mute::TRACKS;
use dkrt_abi::site_frame::SiteFrame;
use dkrt_sdk::{E_CONTEXT, E_DECL_FULL, E_RANGE};
use dkrt_test_support::FakeCore;
use std::sync::Mutex;

/// The mask is one static per process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn started(core: &FakeCore) -> Sequencer {
    let mut slot = MaybeUninit::uninit();
    Sequencer::start_in(core, &mut slot).expect("start");
    // SAFETY: start_in wrote it
    unsafe { slot.assume_init() }
}

fn decide(core: &FakeCore, track: u32) -> Action {
    let mut b = std::vec![0u32; dkrt_abi::site_frame::FRAME_BYTES / 4];
    b.extend([0, track, 0, 0, 0, 0, 0, 0]);
    // SAFETY: the buffer is a builder frame
    let f = unsafe { SiteFrame::from_raw(b.as_mut_ptr()) };
    Sequencer::decide(core, &TrigBuild::from_frame(&f))
}

#[test]
fn the_verbs_change_what_the_interrupt_decides() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    let mut s = started(&core);
    assert_eq!(decide(&core, 2), Action::Continue);
    s.mute(&core, 1, 2).unwrap();
    assert!(s.is_muted(&core, 2));
    assert_eq!(decide(&core, 2), Action::Consumed(TrigBuild::NO_EVENT));
    s.unmute(&core, 1, 2).unwrap();
    assert_eq!(decide(&core, 2), Action::Continue);
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_track_outside_the_mask_is_refused_and_a_full_table_too() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    let mut s = started(&core);
    assert_eq!(s.mute(&core, 1, TRACKS), Err(E_RANGE));
    for holder in 1..=crate::mute_claims::HOLDERS as u8 {
        s.mute(&core, holder, 0).unwrap();
    }
    assert_eq!(s.mute(&core, 99, 1), Err(E_DECL_FULL));
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn a_module_that_goes_gives_its_mutes_back_and_the_others_stay() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    let mut s = started(&core);
    s.mute(&core, 1, 0).unwrap();
    s.mute(&core, 2, 5).unwrap();
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    assert!(!s.is_muted(&core, 0), "detach lifts the module's mute");
    assert!(s.is_muted(&core, 5), "another module's mute stays");
    Provider::<FakeCore>::stop(&mut s, &core);
}

#[test]
fn start_and_stop_leave_no_track_muted() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    let mut s = started(&core);
    s.mute(&core, 1, 7).unwrap();
    Provider::<FakeCore>::stop(&mut s, &core);
    assert!(!s.is_muted(&core, 7), "stop clears the mask");
    let mut s = started(&core);
    s.mute(&core, 1, 7).unwrap();
    let s = started(&core);
    assert!(!s.is_muted(&core, 7), "a reload starts clean");
}

#[test]
fn the_call_mutes_for_the_module_that_runs_and_refuses_a_foreign_context() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let core = FakeCore::new();
    let mut s = started(&core);
    let ctx = core::ptr::null();
    // SAFETY: the context is only compared
    unsafe {
        assert_eq!(
            s.track_mute_call(&core, ctx, 1, 1),
            E_CONTEXT,
            "no module runs"
        );
        core.running.set(3);
        assert_eq!(s.track_mute_call(&core, ctx, 1, 1), 0);
        assert_eq!(s.track_mute_call(&core, ctx, 99, 1), E_RANGE);
    }
    assert!(s.is_muted(&core, 1));
    // SAFETY: as above
    assert_eq!(unsafe { s.track_mute_call(&core, ctx, 1, 0) }, 0);
    assert!(!s.is_muted(&core, 1));
    Provider::<FakeCore>::stop(&mut s, &core);
}
