//! Host tests of the owner objects: `KeyState`, `KeyBindings` and `Shortcuts` (no module; the owner's `Provider` and `Ticker` parts over a `FakeCore`). The callbacks append to a
//! log that the binding's `arg` points to.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::platform::{DeviceProfile, KEY_SLOTS};
use dkrt_abi::profiles::ALL;
use dkrt_abi::provider::{ConsumerId, Provider, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_svc_shortcuts::bindings::{Added, Binding, KeyBindings, MAX_BINDINGS};
use dkrt_svc_shortcuts::chords::{KeyFlags, KeyState, Precedence};
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_test_support::{FakeCore, ServiceCall};

mod support;

/// The owner over a routine that names no code, on a core whose image has `key_subscribers` (`support`).
use support::Owner as Shortcuts;

// logical key numbers of these tests, and the panel codes they have on the test device
const TRK: u8 = 1;
const YES: u8 = 2;
const TRIG1: u8 = 3;
const OTHER: u8 = 4;
const C_TRK: u32 = 16;
const C_YES: u32 = 10;
const C_TRIG1: u32 = 25;
const C_OTHER: u32 = 11;
const RELEASE: u32 = KeyFlags::RELEASE;
const REPEAT: u32 = KeyFlags::REPEAT;

type Log = Vec<String>;

unsafe extern "C" fn on(arg: *mut u8, index: u32) {
    (*(arg as *mut Log)).push(format!("on{index}"));
}
unsafe extern "C" fn off(arg: *mut u8, index: u32) {
    (*(arg as *mut Log)).push(format!("off{index}"));
}
unsafe extern "C" fn on_b(arg: *mut u8, _index: u32) {
    (*(arg as *mut Log)).push("on-b".into());
}

fn device() -> DeviceProfile {
    let mut p = ALL[0];
    p.key_codes = [0; KEY_SLOTS];
    p.key_codes[TRK as usize] = C_TRK as u8;
    p.key_codes[YES as usize] = C_YES as u8;
    p.key_codes[TRIG1 as usize] = C_TRIG1 as u8;
    p.key_codes[OTHER as usize] = C_OTHER as u8;
    p
}

/// The core of this test's thread, with modules 1 to 8 loaded: every callback of the test is made over it and fired over it, because the device address of a callback is the one its
/// core's map gave it.
fn loaded_core() -> &'static FakeCore {
    std::thread_local! {
        static CORE: &'static FakeCore = {
            let core: &'static FakeCore = Box::leak(Box::new(FakeCore::new()));
            for owner in 1..=8 {
                core.load_module(owner, b"test/module");
            }
            core
        };
    }
    CORE.with(|core| *core)
}

fn binding(owner: u8, keys: [u8; 2], log: &mut Log) -> Binding {
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = KeyPair::new(keys[0], KeyRange::single(keys[1]));
    let arg = log as *mut Log as *mut u8;
    // SAFETY: the callbacks are test functions
    unsafe {
        b.on = ModuleCallback::of(loaded_core(), owner, on, arg);
        b.off = ModuleCallback::of(loaded_core(), owner, off, arg);
    }
    b
}

/// The UI pass of a phase: `Ticker::tick`.
fn pass(s: &mut Shortcuts, phase: u32) {
    Ticker::tick(s, loaded_core(), phase);
}

/// The module of `owner` unloads: `Provider::detach`.
fn detach(s: &mut Shortcuts, owner: u8) {
    Provider::detach(s, loaded_core(), ConsumerId::new(owner));
}

/// One key event and the UI pass after it; the verdict. (`event` below does not run the pass.)
fn key(s: &mut Shortcuts, p: &DeviceProfile, code: u32, flags: u32) -> Verdict {
    let v = s.on_key(p, code, flags, || None, |_| Precedence::global_only());
    pass(s, tick_phase::EARLY);
    v
}

/// One key event only: the module's calls wait for the UI pass.
fn event(s: &mut Shortcuts, p: &DeviceProfile, code: u32, flags: u32) -> Verdict {
    s.on_key(p, code, flags, || None, |_| Precedence::global_only())
}

#[test]
fn key_state_holds_a_key_from_its_press_to_its_release() {
    let mut k = KeyState::new();
    assert!(!k.is_held(5));
    k.press(5);
    k.press(5);
    assert!(k.is_held(5) && !k.is_held(6));
    k.release(5);
    assert!(!k.is_held(5));
    // DK_KEY_NONE and a number past the table are never held
    k.press(0);
    k.press(KEY_SLOTS as u32);
    assert!(!k.is_held(0) && !k.is_held(KEY_SLOTS as u32));
}

#[test]
fn the_first_owner_of_a_key_pair_keeps_its_binding_and_a_later_one_takes_over_when_it_leaves() {
    let mut log = Log::new();
    let mut t = KeyBindings::new();
    assert_eq!(t.bind(binding(1, [TRK, YES], &mut log)), Added::Enabled);
    let mut second = binding(2, [TRK, YES], &mut log);
    // SAFETY: a test function
    second.on = unsafe { ModuleCallback::of(loaded_core(), 2, on_b, core::ptr::null_mut()) };
    assert_eq!(t.bind(second), Added::Disabled { owner: 1 });
    // another pair is no clash
    assert_eq!(t.bind(binding(2, [TRK, OTHER], &mut log)), Added::Enabled);
    assert_eq!(t.count(), 3);
    let held = |k: u32| k == u32::from(TRK);
    let (i, _) = t
        .completed(u32::from(YES), held, &Precedence::global_only())
        .unwrap();
    assert_eq!(t.get(i).unwrap().owner, 1);
    t.unbind(1);
    let (i, _) = t
        .completed(u32::from(YES), held, &Precedence::global_only())
        .unwrap();
    assert_eq!(
        t.get(i).unwrap().owner,
        2,
        "the disabled binding is enabled when its keeper is gone"
    );
    assert!(t
        .get(i)
        .unwrap()
        .on
        .is_some_and(|f| f.address() == dkrt_abi::dev_addr::DevAddr::of_code(on_b as *const ())));
    t.unbind(2);
    assert_eq!(t.count(), 0);
    assert!(t
        .completed(u32::from(YES), held, &Precedence::global_only())
        .is_none());
}

#[test]
fn a_binding_needs_its_first_key_held_and_a_full_table_refuses() {
    let mut log = Log::new();
    let mut t = KeyBindings::new();
    t.bind(binding(1, [TRK, YES], &mut log));
    assert!(t
        .completed(u32::from(YES), |_| false, &Precedence::global_only())
        .is_none());
    assert!(t
        .completed(
            u32::from(OTHER),
            |k| k == u32::from(TRK),
            &Precedence::global_only()
        )
        .is_none());
    assert_eq!(t.count_of(1), 1);
    for i in 1..MAX_BINDINGS {
        assert_eq!(
            t.bind(binding(2, [TRK, (10 + i) as u8], &mut log)),
            Added::Enabled
        );
    }
    assert_eq!(t.bind(binding(3, [TRK, 60], &mut log)), Added::Full);
}

fn with_shortcut(p: &DeviceProfile) -> (Shortcuts, Box<Log>) {
    let _ = p;
    let mut log = Box::new(Log::new());
    let mut s = Shortcuts::new();
    s.bindings_mut().bind(binding(1, [TRK, YES], &mut log));
    (s, log)
}

#[test]
fn holding_the_first_key_and_pressing_the_second_calls_on_then_off_on_release() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    // the first key is never swallowed
    assert_eq!(key(&mut s, &p, C_TRK, 0), Verdict::Pass);
    assert!(log.is_empty());
    // the second key completes the binding and is swallowed
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Swallow);
    assert_eq!(*log, ["on0"]);
    assert!(s.active().is_some());
    // its repeats and its release are swallowed, and the release calls `off`
    assert_eq!(key(&mut s, &p, C_YES, REPEAT), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on0", "off0"]);
    assert!(s.active().is_none());
    // releasing the first key afterwards passes and calls nothing
    assert_eq!(key(&mut s, &p, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on0", "off0"]);
}

#[test]
fn the_ui_pass_runs_each_callback_through_the_core_as_the_owner_of_its_binding() {
    let p = device();
    let mut log = Box::new(Log::new());
    let mut s = Shortcuts::new();
    s.bindings_mut().bind(binding(7, [TRK, YES], &mut log));
    let core = loaded_core();
    s.on_key(&p, C_TRK, 0, || None, |_| Precedence::global_only());
    s.on_key(&p, C_YES, 0, || None, |_| Precedence::global_only());
    s.on_key(&p, C_YES, RELEASE, || None, |_| Precedence::global_only());
    assert!(log.is_empty(), "the key hook runs no module code");
    Ticker::tick(&mut s, core, tick_phase::EARLY);
    assert_eq!(*log, ["on0", "off0"]);
    assert_eq!(
        core.calls(),
        [
            ServiceCall::CallModule { owner: 7, index: 0 },
            ServiceCall::CallModule { owner: 7, index: 0 },
        ]
    );
    assert_eq!(core.current_source(), 0, "the core gave the source back");
}

/// The key pair of the binding of `owner`, pressed and released, and the UI pass over `core`.
fn press_and_release(s: &mut Shortcuts, p: &DeviceProfile, core: &FakeCore) {
    s.on_key(p, C_TRK, 0, || None, |_| Precedence::global_only());
    s.on_key(p, C_YES, 0, || None, |_| Precedence::global_only());
    s.on_key(p, C_YES, RELEASE, || None, |_| Precedence::global_only());
    Ticker::tick(s, core, tick_phase::EARLY);
}

#[test]
fn a_callback_of_a_module_that_is_unloaded_is_not_run() {
    let p = device();
    let mut log = Box::new(Log::new());
    let mut s = Shortcuts::new();
    let core = loaded_core();
    s.bindings_mut().bind(binding(5, [TRK, YES], &mut log));
    core.unload_module(5);
    press_and_release(&mut s, &p, core);
    assert!(log.is_empty(), "nothing ran in the freed code");
    assert!(core.calls().is_empty(), "the core refused both calls");
}

#[test]
fn a_callback_of_a_module_whose_slot_was_loaded_again_is_not_run() {
    let p = device();
    let mut log = Box::new(Log::new());
    let mut s = Shortcuts::new();
    let core = loaded_core();
    s.bindings_mut().bind(binding(5, [TRK, YES], &mut log));
    // the module unloads and another one takes its record
    core.unload_module(5);
    core.load_module(5, b"test/other");
    press_and_release(&mut s, &p, core);
    assert!(
        log.is_empty(),
        "the earlier module's code did not run as the new one"
    );
    assert!(core.calls().is_empty());
}

#[test]
fn releasing_the_first_key_first_calls_off_once_and_the_second_keys_release_changes_nothing() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_YES, 0);
    assert_eq!(key(&mut s, &p, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on0", "off0"]);
    // the release of the second key is core/input's (it follows the receiver of its press): nothing here changes
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on0", "off0"]);
    // a later plain press of the second key is not a swallowed one
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
}

#[test]
fn other_keys_pass_while_a_binding_is_active_and_the_first_keys_repeat_passes() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_YES, 0);
    // a trig key under the first key selects a track as stock, and it does not end the binding
    assert_eq!(key(&mut s, &p, C_TRIG1, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_TRIG1, RELEASE), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_TRK, REPEAT), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_OTHER, 0), Verdict::Pass);
    assert_eq!(*log, ["on0"]);
    assert!(s.active().is_some());
}

#[test]
fn the_second_key_alone_or_before_the_first_key_does_nothing() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_TRK, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert!(log.is_empty() && s.active().is_none());
}

#[test]
fn a_panel_code_without_a_logical_key_passes() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    assert_eq!(key(&mut s, &p, 99, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &p, 0, 0), Verdict::Pass);
    assert!(log.is_empty());
}

#[test]
fn a_key_the_device_lacks_leaves_the_shortcut_inactive() {
    let mut p = device();
    p.key_codes[YES as usize] = 0;
    let (mut s, log) = with_shortcut(&p);
    key(&mut s, &p, C_TRK, 0);
    // the code that YES has on the other device is no key of this one
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Pass);
    assert!(log.is_empty() && s.active().is_none());
}

#[test]
fn detaching_the_owner_of_the_active_binding_ends_it_without_calling_its_code() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_YES, 0);
    detach(&mut s, 1);
    assert!(s.active().is_none() && s.bindings().count() == 0);
    assert_eq!(*log, ["on0"], "the module's code is gone: no `off`");
    // the key state stays (the keys are still down): the second key's release is swallowed once, as the stock firmware never saw the press
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(
        key(&mut s, &p, C_YES, RELEASE),
        Verdict::Pass,
        "swallowed once"
    );
    // the first key is still held: a binding that a module adds now completes with it
    let mut log2 = Box::new(Log::new());
    s.bindings_mut().bind(binding(2, [TRK, YES], &mut log2));
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Swallow);
    assert_eq!(*log2, ["on0"]);
    // nothing is bound once that module is gone too
    detach(&mut s, 2);
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Pass);
}

#[test]
fn a_binding_that_is_not_active_is_not_ended_by_another_owner_leaving() {
    let p = device();
    let mut log = Box::new(Log::new());
    let mut s = Shortcuts::new();
    s.bindings_mut().bind(binding(1, [TRK, YES], &mut log));
    s.bindings_mut().bind(binding(2, [TRK, OTHER], &mut log));
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_YES, 0);
    detach(&mut s, 2);
    assert!(s.active().is_some_and(|b| b.owner == 1));
    key(&mut s, &p, C_YES, RELEASE);
    assert_eq!(*log, ["on0", "off0"]);
}

#[test]
fn only_one_binding_is_active_and_the_first_owner_of_a_pair_is_the_one_called() {
    let p = device();
    let mut log = Box::new(Log::new());
    let mut s = Shortcuts::new();
    s.bindings_mut().bind(binding(1, [TRK, YES], &mut log));
    s.bindings_mut().bind(binding(2, [TRK, YES], &mut log));
    s.bindings_mut().bind(binding(2, [TRK, OTHER], &mut log));
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_YES, 0);
    assert_eq!(
        *log,
        ["on0"],
        "the second owner's binding of the same pair is disabled"
    );
    // a second combination while the first is active passes
    assert_eq!(key(&mut s, &p, C_OTHER, 0), Verdict::Pass);
    assert_eq!(*log, ["on0"]);
}

#[test]
fn start_makes_an_owner_with_nothing_bound_held_or_queued_and_a_closed_builder() {
    let _g = dkrt_test_support::contract::locked();
    let core = support::core_with_table();
    let mut s = dkrt_test_support::start_boxed::<Shortcuts>(&core).unwrap();
    assert!(s.active().is_none() && s.bindings().count() == 0 && s.pending() == 0);
    let p = device();
    let mut log = Box::new(Log::new());
    s.bindings_mut().bind(binding(1, [TRK, YES], &mut log));
    assert_eq!(
        key(&mut s, &p, C_YES, 0),
        Verdict::Pass,
        "the second key alone passes: no key is held"
    );
    assert!(s.active().is_none());
    key(&mut s, &p, C_YES, RELEASE);
    key(&mut s, &p, C_TRK, 0);
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Swallow);
    assert_eq!(*log, ["on0"]);
}

#[test]
fn the_hook_runs_no_module_code_the_ui_pass_makes_the_calls_in_order() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    assert_eq!(event(&mut s, &p, C_TRK, 0), Verdict::Pass);
    assert_eq!(event(&mut s, &p, C_YES, 0), Verdict::Swallow);
    assert!(log.is_empty(), "on_key called no module code");
    assert_eq!(s.pending(), 1);
    // a fast tap: the release comes before the UI pass; on is still called before off
    assert_eq!(event(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert!(log.is_empty());
    assert_eq!(s.pending(), 2);
    pass(&mut s, tick_phase::EARLY);
    assert_eq!(*log, ["on0", "off0"]);
    assert_eq!(s.pending(), 0);
    pass(&mut s, tick_phase::EARLY);
    assert_eq!(*log, ["on0", "off0"], "each call is made once");
}

#[test]
fn a_detach_drops_the_calls_of_that_owner_that_wait() {
    let p = device();
    let mut log = Box::new(Log::new());
    let mut log2 = Box::new(Log::new());
    let mut s = Shortcuts::new();
    s.bindings_mut().bind(binding(1, [TRK, YES], &mut log));
    s.bindings_mut().bind(binding(2, [TRK, OTHER], &mut log2));
    event(&mut s, &p, C_TRK, 0);
    event(&mut s, &p, C_YES, 0);
    event(&mut s, &p, C_YES, RELEASE);
    event(&mut s, &p, C_OTHER, 0);
    assert_eq!(s.pending(), 3);
    detach(&mut s, 1);
    assert_eq!(s.pending(), 1, "only the calls of owner 2 are left");
    pass(&mut s, tick_phase::EARLY);
    assert!(log.is_empty(), "owner 1's code is gone: nothing of it runs");
    assert_eq!(*log2, ["on0"]);
}

#[test]
fn a_press_with_the_repeat_flag_of_a_held_trigger_calls_on_once() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    key(&mut s, &p, C_TRK, 0);
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Swallow);
    assert_eq!(key(&mut s, &p, C_YES, REPEAT), Verdict::Pass);
    assert_eq!(*log, ["on0"]);
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on0", "off0"]);
}

#[test]
fn a_new_down_of_a_key_whose_release_never_came_starts_again_from_the_true_state() {
    // the release of the trigger was skipped (a masked event): its next press is a new down, not a repeat, so the chord fires again and the hold's state is as the events say
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    key(&mut s, &p, C_TRK, 0);
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Swallow);
    assert_eq!(
        key(&mut s, &p, C_YES, 0),
        Verdict::Swallow,
        "no release in between: the press is a new down"
    );
    assert_eq!(
        *log,
        ["on0", "off0", "on0"],
        "the earlier press is over first, so every on has its off"
    );
}

#[test]
fn the_hold_keys_release_reaches_the_service_so_the_next_trigger_does_not_fire_from_a_stale_hold() {
    // core/input offers every event to every subscriber: the hold's release is seen even when the trigger's page is open and a view took the release in the old design
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_YES, 0);
    key(&mut s, &p, C_TRK, RELEASE);
    key(&mut s, &p, C_YES, RELEASE);
    assert!(!s_is_held(&mut s, &p));
    assert_eq!(*log, ["on0", "off0"]);
    assert_eq!(
        key(&mut s, &p, C_YES, 0),
        Verdict::Pass,
        "no hold: no chord"
    );
    assert_eq!(*log, ["on0", "off0"]);
}

fn s_is_held(s: &mut Shortcuts, p: &DeviceProfile) -> bool {
    // a trigger press with the hold up fires nothing: the binding is complete only when the hold is held
    let before = s.pending();
    let verdict = key(s, p, C_YES, 0);
    key(s, p, C_YES, RELEASE);
    verdict == Verdict::Swallow && s.pending() > before
}

/// The firmware's flags word is read with the device's bits: a clear press bit is a release whatever the other bits say; the repeat bit on a press is a repeat.
#[test]
fn the_firmware_flags_become_release_repeat_or_press() {
    for p in ALL {
        let b = p.key_flags;
        let bit = |n: u8| 1u32 << n;
        assert_eq!(KeyFlags::classify(&p, bit(b.press)), 0, "{}: press", p.name);
        assert_eq!(
            KeyFlags::classify(&p, bit(b.press) | bit(b.func)),
            0,
            "{}: press with FUNC",
            p.name
        );
        assert_eq!(
            KeyFlags::classify(&p, bit(b.press) | bit(b.repeat)),
            REPEAT,
            "{}: repeat",
            p.name
        );
        assert_eq!(
            KeyFlags::classify(&p, bit(b.release)),
            RELEASE,
            "{}: release",
            p.name
        );
        assert_eq!(KeyFlags::classify(&p, 0), RELEASE, "{}: no bit", p.name);
        assert_eq!(
            KeyFlags::classify(&p, bit(b.repeat)),
            RELEASE,
            "{}: a clear press bit is a release",
            p.name
        );
    }
}

#[test]
fn the_tick_makes_the_queued_calls_in_order_in_the_early_phase_only() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    event(&mut s, &p, C_TRK, 0);
    event(&mut s, &p, C_YES, 0);
    event(&mut s, &p, C_YES, RELEASE);
    assert_eq!(s.pending(), 2);
    for phase in [tick_phase::LATE, tick_phase::LAST] {
        pass(&mut s, phase);
        assert!(log.is_empty(), "phase {phase}: no call is made");
        assert_eq!(s.pending(), 2);
    }
    pass(&mut s, tick_phase::EARLY);
    assert_eq!(*log, ["on0", "off0"], "on before off, as the events came");
    assert_eq!(s.pending(), 0);
}

#[test]
fn a_detach_of_an_owner_that_never_attached_changes_nothing() {
    let p = device();
    let (mut s, log) = with_shortcut(&p);
    event(&mut s, &p, C_TRK, 0);
    event(&mut s, &p, C_YES, 0);
    detach(&mut s, 7);
    assert_eq!((s.bindings().count(), s.pending()), (1, 1));
    assert!(s.active().is_some());
    pass(&mut s, tick_phase::EARLY);
    assert_eq!(*log, ["on0"]);
}

#[test]
fn start_in_gives_the_initial_state_over_whatever_the_slot_held() {
    use core::mem::MaybeUninit;
    let core = support::core_with_table();
    let mut slot = MaybeUninit::<Shortcuts>::uninit();
    // a slot that holds the bytes of an earlier life
    unsafe { slot.as_mut_ptr().write_bytes(0xA5, 1) };
    dkrt_test_support::starting(&core, || {
        <Shortcuts as Provider<FakeCore>>::start_in(&core, &mut slot)
    })
    .unwrap();
    // SAFETY: `start_in` initialised the slot.
    let s = unsafe { slot.assume_init_mut() };
    assert_eq!((s.pending(), s.bindings().count()), (0, 0));
    assert!(s.active().is_none());
    assert!(s.actions().is_empty());
    // and it works like a state made by `start`
    let mut log = Log::new();
    s.bindings_mut().bind(binding(1, [TRK, YES], &mut log));
    assert_eq!(s.bindings().count(), 1);
}

/// A service reload while a swallowed key is held: the new owner never saw the press, so the release is the firmware's (`Pass`) and queues nothing. The module that bound the key is
/// down meanwhile (its `off` was dropped by `detach`, as for an unload).
#[test]
fn a_service_started_again_passes_the_release_of_a_key_it_never_saw_pressed_and_calls_nothing() {
    let _g = dkrt_test_support::contract::locked();
    let p = device();
    let core = support::core_with_table();
    let mut s = dkrt_test_support::start_boxed::<Shortcuts>(&core).unwrap();
    let mut log = Box::new(Log::new());
    s.bindings_mut().bind(binding(1, [TRK, YES], &mut log));
    key(&mut s, &p, C_TRK, 0);
    assert_eq!(key(&mut s, &p, C_YES, 0), Verdict::Swallow);
    assert_eq!(*log, ["on0"]);
    // the closure goes down: the module's bindings and the active one end without module code
    detach(&mut s, 1);
    assert_eq!(*log, ["on0"], "detach calls no module code");
    drop(s);
    // the service stops: the table clears its row, and the new copy takes a row again
    core.tables()
        .vacate(dkrt_test_support::SERVICE_PACKAGE, true);
    let mut s = dkrt_test_support::start_boxed::<Shortcuts>(&core).unwrap();
    assert!(s.active().is_none() && s.bindings().count() == 0 && s.pending() == 0);
    assert_eq!(key(&mut s, &p, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(s.pending(), 0);
    assert_eq!(*log, ["on0"]);
}

// the group keys of the group tests: the press range is TRIG1.. (three keys here), the hold key is TRK
const GROUP: KeyRange = KeyRange::new(TRIG1, 3);
const C_TRIG2: u32 = 26;
const C_TRIG3: u32 = 27;

/// A binding of owner 1: hold TRK, press a key of `GROUP`.
fn with_group() -> (Shortcuts, Box<Log>) {
    let mut log = Box::new(Log::new());
    let mut s = Shortcuts::new();
    let mut b = binding(1, [TRK, TRIG1], &mut log);
    b.keys = KeyPair::new(TRK, GROUP);
    s.bindings_mut().bind(b);
    (s, log)
}

fn group_device() -> DeviceProfile {
    let mut p = device();
    p.key_codes[(TRIG1 + 1) as usize] = C_TRIG2 as u8;
    p.key_codes[(TRIG1 + 2) as usize] = C_TRIG3 as u8;
    p
}

#[test]
fn a_press_in_a_group_calls_on_with_its_index_and_off_when_it_is_released() {
    let p = group_device();
    let (mut s, log) = with_group();
    assert_eq!(key(&mut s, &p, C_TRK, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &p, C_TRIG3, 0), Verdict::Swallow);
    assert_eq!(*log, ["on2"]);
    assert_eq!(key(&mut s, &p, C_TRIG3, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on2", "off2"]);
    assert_eq!(key(&mut s, &p, C_TRIG2, 0), Verdict::Swallow);
    assert_eq!(
        *log,
        ["on2", "off2", "on1"],
        "the next press of the group fires again"
    );
}

#[test]
fn while_the_hold_key_stays_down_each_press_in_the_group_fires_again_with_the_earlier_off_first() {
    let p = group_device();
    let (mut s, log) = with_group();
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_TRIG1, 0);
    // a second group key while the first is still down
    assert_eq!(key(&mut s, &p, C_TRIG2, 0), Verdict::Swallow);
    assert_eq!(*log, ["on0", "off0", "on1"]);
    // both releases are swallowed (the stock firmware saw neither press); only the latest key's release calls off
    assert_eq!(key(&mut s, &p, C_TRIG1, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on0", "off0", "on1"]);
    assert_eq!(key(&mut s, &p, C_TRIG2, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on0", "off0", "on1", "off1"]);
    // the hold key is never swallowed
    assert_eq!(key(&mut s, &p, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(log.len(), 4);
}

#[test]
fn releasing_the_hold_key_ends_the_active_group_press_with_its_index() {
    let p = group_device();
    let (mut s, log) = with_group();
    key(&mut s, &p, C_TRK, 0);
    key(&mut s, &p, C_TRIG2, 0);
    assert_eq!(key(&mut s, &p, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(*log, ["on1", "off1"]);
}

#[test]
fn a_key_outside_the_group_passes_and_a_group_press_needs_the_hold_key() {
    let p = group_device();
    let (mut s, log) = with_group();
    assert_eq!(key(&mut s, &p, C_TRIG1, 0), Verdict::Pass, "no hold key");
    key(&mut s, &p, C_TRIG1, RELEASE);
    key(&mut s, &p, C_TRK, 0);
    assert_eq!(
        key(&mut s, &p, C_OTHER, 0),
        Verdict::Pass,
        "not in the group"
    );
    assert!(log.is_empty());
}

#[test]
fn a_group_and_a_single_key_of_it_clash_and_the_first_owner_keeps_the_keys() {
    let mut log = Log::new();
    let mut t = KeyBindings::new();
    let mut group = binding(1, [TRK, TRIG1], &mut log);
    group.keys = KeyPair::new(TRK, GROUP);
    assert_eq!(t.bind(group), Added::Enabled);
    let single = binding(2, [TRK, TRIG1 + 1], &mut log);
    assert_eq!(t.bind(single), Added::Disabled { owner: 1 });
    // another hold key shares no binding with the group
    assert_eq!(
        t.bind(binding(2, [YES, TRIG1 + 1], &mut log)),
        Added::Enabled
    );
    // a group counts as one binding of its owner
    assert_eq!(t.count_of(1), 1);
    let held = |k: u32| k == u32::from(TRK);
    let (i, index) = t
        .completed(u32::from(TRIG1 + 2), held, &Precedence::global_only())
        .unwrap();
    assert_eq!((t.get(i).unwrap().owner, index), (1, 2));
}

#[test]
fn two_groups_that_overlap_in_part_clash_and_two_that_only_touch_do_not() {
    let mut log = Log::new();
    let mut t = KeyBindings::new();
    let mut first = binding(1, [TRK, TRIG1], &mut log);
    first.keys = KeyPair::new(TRK, GROUP); // TRIG1 ..= TRIG1 + 2
    assert_eq!(t.bind(first), Added::Enabled);
    let mut partial = binding(2, [TRK, TRIG1 + 2], &mut log);
    partial.keys = KeyPair::new(TRK, KeyRange::new(TRIG1 + 2, 3)); // shares TRIG1 + 2
    assert_eq!(t.bind(partial), Added::Disabled { owner: 1 });
    let mut next = binding(3, [TRK, TRIG1 + 3], &mut log);
    next.keys = KeyPair::new(TRK, KeyRange::new(TRIG1 + 3, 3)); // starts where the first ends
    assert_eq!(t.bind(next), Added::Enabled);
}
