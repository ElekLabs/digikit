//! The owner's lifecycle over a `FakeCore`: the state is made in place from zero bytes, `start` opens the host and sets the settings overlay, `stop` takes it away, a failed
//! `open` leaves the core untouched.
use core::mem::MaybeUninit;
use dkrt_abi::provider::{Provider, State};
use dkrt_svc_project::engine::{HookRecord, Pending, ProjectService, StoreJob};
use dkrt_svc_project::project::{Host, Project};
use dkrt_test_support::FakeCore;

mod host;
use host::{TestHost, FIRMWARE_SLOT, LIVE_PHASE, OPEN_FAILS, SLOT_READABLE, TABLE};

type Owner = Project<TestHost>;

/// `start_in` writes zero bytes for the whole state; that is the initial state only when a zeroed engine acts as `ProjectService::new()` does: both are driven through the
/// same project change and must show the same slot and status at each step. (The padding of `new()` is not zero, so the bytes are not compared.)
#[test]
fn a_zeroed_engine_acts_as_a_new_one() {
    let mut zeroed = Box::new(MaybeUninit::<ProjectService>::zeroed());
    // SAFETY: the contract of `Host` and of `start_in`: zero bytes are a valid initial state; this test checks it by behaviour
    let zeroed = unsafe { zeroed.assume_init_mut() };
    let mut fresh = Box::new(ProjectService::new());
    let mut env = TestHost;
    let (job_zeroed, job_fresh) = (StoreJob::new(), StoreJob::new());
    // the tick takes the record and clears it: one record for each engine
    let change = || {
        HookRecord::new(Pending {
            slot_val: 3,
            slot_flag: 1,
            ..Pending::new()
        })
    };
    for step in 0..6 {
        let (for_zeroed, for_fresh) = if step == 0 {
            (change(), change())
        } else {
            (HookRecord::default(), HookRecord::default())
        };
        zeroed.tick(&mut env, &for_zeroed, &job_zeroed);
        fresh.tick(&mut env, &for_fresh, &job_fresh);
        assert_eq!(zeroed.slot(), fresh.slot(), "slot at step {step}");
        assert_eq!(zeroed.status(), fresh.status(), "status at step {step}");
        assert_eq!(zeroed.current(), fresh.current(), "current at step {step}");
    }
    assert_eq!(fresh.slot(), 3);
}

#[test]
fn start_sets_the_overlay_once_and_stop_takes_it_away() {
    let core = FakeCore::new();
    assert!(core.settings_overlay.get().is_null());
    let mut slot = MaybeUninit::<Owner>::uninit();
    Provider::start_in(&core, &mut slot).expect("start");
    assert_eq!(core.settings_overlay.get(), &TABLE as *const _);
    // SAFETY: `start_in` made it
    let owner = unsafe { slot.assume_init_mut() };
    assert_eq!(
        owner.engine().slot(),
        -1,
        "no project is current before the first tick"
    );
    Provider::stop(owner, &core);
    assert!(core.settings_overlay.get().is_null());
}

#[test]
fn a_failed_open_is_the_status_of_start_and_sets_no_overlay() {
    let core = FakeCore::new();
    OPEN_FAILS.with(|f| f.set(-73));
    let mut slot = MaybeUninit::<Owner>::uninit();
    let r = <Owner as Provider<FakeCore>>::start_in(&core, &mut slot);
    OPEN_FAILS.with(|f| f.set(0));
    assert_eq!(r, Err(-73));
    assert!(core.settings_overlay.get().is_null());
}

/// The first start of a live bring-up: `start_in`, then `import(None)` as the runtime calls them.
fn first_start(core: &FakeCore, live: bool) -> (Box<MaybeUninit<Owner>>, Result<(), i32>) {
    start_with(core, live, None)
}

/// `start_in`, then `import(from)`.
fn start_with(
    core: &FakeCore,
    live: bool,
    from: Option<&[u8]>,
) -> (Box<MaybeUninit<Owner>>, Result<(), i32>) {
    LIVE_PHASE.with(|s| s.set(live as u32));
    let mut slot = Box::new(MaybeUninit::<Owner>::uninit());
    Provider::start_in(core, &mut slot).expect("start");
    // SAFETY: `start_in` made it
    let owner = unsafe { slot.assume_init_mut() };
    let r = State::import(owner, core, from);
    LIVE_PHASE.with(|s| s.set(0));
    (slot, r)
}

/// A start in a live job: the stock setter has run, so the service binds from the firmware's slot byte.
#[test]
fn a_live_start_binds_the_project_that_is_current_from_the_slot_byte() {
    let core = FakeCore::new();
    FIRMWARE_SLOT.with(|s| s.set(Some(3)));
    let (mut slot, r) = first_start(&core, true);
    FIRMWARE_SLOT.with(|s| s.set(None));
    r.expect("start");
    // SAFETY: made by `first_start`
    let owner = unsafe { slot.assume_init_mut() };
    FIRMWARE_SLOT.with(|s| s.set(Some(3)));
    let job = owner.host().job();
    for _ in 0..6 {
        owner.tick(&HookRecord::default(), job);
    }
    FIRMWARE_SLOT.with(|s| s.set(None));
    assert_eq!(owner.engine().slot(), 3, "bound with no setter call");
}

/// Where the port does not resolve the slot byte a live first start would run unbound, so its start fails (the loader reports a start failure).
#[test]
fn a_live_start_without_a_readable_slot_refuses_its_own_start() {
    let core = FakeCore::new();
    SLOT_READABLE.with(|s| s.set(false));
    let (_slot, r) = first_start(&core, true);
    SLOT_READABLE.with(|s| s.set(true));
    assert_eq!(r, Err(dkrt_sdk::E_MISSING));
}

/// A start at the boot needs no read: the setter names the project later.
#[test]
fn a_boot_start_does_not_need_the_slot_byte() {
    let core = FakeCore::new();
    SLOT_READABLE.with(|s| s.set(false));
    let (_slot, r) = first_start(&core, false);
    SLOT_READABLE.with(|s| s.set(true));
    r.expect("start");
    assert_eq!(core.settings_overlay.get(), &TABLE as *const _);
}

/// A carry that the checks refuse during a live job is a start with none: the project is bound from the slot byte, as the setter will not run for it.
#[test]
fn a_refused_carry_in_a_live_job_binds_from_the_slot_byte() {
    let core = FakeCore::new();
    FIRMWARE_SLOT.with(|s| s.set(Some(3)));
    let (mut slot, r) = start_with(&core, true, Some(&[1, 2, 3]));
    r.expect("start");
    // SAFETY: made by `start_with`
    let owner = unsafe { slot.assume_init_mut() };
    let job = owner.host().job();
    for _ in 0..6 {
        owner.tick(&HookRecord::default(), job);
    }
    FIRMWARE_SLOT.with(|s| s.set(None));
    assert_eq!(owner.engine().slot(), 3);
}

/// The same refused carry with an unreadable slot byte fails the start, like a first one.
#[test]
fn a_refused_carry_in_a_live_job_without_a_readable_slot_refuses_its_own_start() {
    let core = FakeCore::new();
    SLOT_READABLE.with(|s| s.set(false));
    let (_slot, r) = start_with(&core, true, Some(&[1, 2, 3]));
    SLOT_READABLE.with(|s| s.set(true));
    assert_eq!(r, Err(dkrt_sdk::E_MISSING));
}
