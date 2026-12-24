//! Host tests of the owner objects: `KeyState` and `Shortcuts` over a `FakeCore` that lists the modules of `support::Modules`: what a key press decides, what the UI pass fires
//! (`CoreApi::fire`, recorded by the core), and what a module that goes leaves behind.
use dkrt_abi::platform::{DeviceProfile, KEY_SLOTS};
use dkrt_abi::profiles::{ALL, KEY_GROUP_BASE};
use dkrt_abi::provider::{Provider, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::keys;
use dkrt_svc_shortcuts::chords::{KeyFlags, KeyState, Precedence};
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_test_support::FakeCore;

mod support;

/// The owner over a routine that names no code, on a core whose image has `key_subscribers` (`support`).
use support::Owner as Shortcuts;
use support::{act, target, Modules};

// the logical keys of these tests, and the panel codes they have on the test device
const TRK: u32 = keys::TRK;
const YES: u32 = keys::YES;
const TRIG1: u32 = keys::TRIG1;
const OTHER: u32 = keys::NO;
const PANEL: DeviceProfile = ALL[0];
const C_TRK: u32 = PANEL.key_codes[TRK as usize] as u32;
const C_YES: u32 = PANEL.key_codes[YES as usize] as u32;
const C_TRIG1: u32 = PANEL.key_codes[TRIG1 as usize] as u32;
const C_TRIG2: u32 = PANEL.key_codes[TRIG1 as usize + 1] as u32;
const C_TRIG3: u32 = PANEL.key_codes[TRIG1 as usize + 2] as u32;
const C_OTHER: u32 = PANEL.key_codes[OTHER as usize] as u32;
const RELEASE: u32 = KeyFlags::RELEASE;
const REPEAT: u32 = KeyFlags::REPEAT;

/// The calls the core was asked to fire, as `on<index>` and `off<index>`, those of module `owner`.
fn calls_of(core: &FakeCore, owner: u8) -> Vec<String> {
    core.fired()
        .into_iter()
        .filter(|(t, ..)| t.module.0 == u32::from(owner))
        .map(|(_, index, down)| format!("{}{index}", if down { "on" } else { "off" }))
        .collect()
}

/// The calls of module 1.
fn log(core: &FakeCore) -> Vec<String> {
    calls_of(core, 1)
}

/// A core of the test device and a service that read these bindings: the module `owner` has one action `a<press>` for each `(owner, hold, press)`.
fn bound(bindings: &[(u8, u32, u32)]) -> (Shortcuts, FakeCore, Modules) {
    let core = support::session::core(&PANEL);
    let mut m = Modules::default();
    let mut s = Shortcuts::new();
    load(&mut m, &core, bindings);
    s.refresh(&core);
    (s, core, m)
}

fn load(m: &mut Modules, core: &FakeCore, bindings: &[(u8, u32, u32)]) {
    for owner in 1..=8 {
        let acts: Vec<_> = bindings
            .iter()
            .filter(|b| b.0 == owner)
            .map(|&(_, hold, press)| act(&format!("a{press}"), hold, press))
            .collect();
        if !acts.is_empty() {
            m.load(core, owner, &acts);
        }
    }
}

/// The module of `owner` unloads, and the service reads the list.
fn unload(s: &mut Shortcuts, core: &FakeCore, m: &mut Modules, owner: u8) {
    m.unload(core, owner);
    s.refresh(core);
}

/// The UI pass of a phase: `Ticker::tick`.
fn pass(s: &mut Shortcuts, core: &FakeCore, phase: u32) {
    Ticker::tick(s, core, phase);
}

/// One key event and the UI pass after it; the verdict. (`event` below does not run the pass.)
fn key(s: &mut Shortcuts, core: &FakeCore, code: u32, flags: u32) -> Verdict {
    let v = event(s, code, flags);
    pass(s, core, tick_phase::EARLY);
    v
}

/// One key event only: the module's calls wait for the UI pass.
fn event(s: &mut Shortcuts, code: u32, flags: u32) -> Verdict {
    s.on_key(&PANEL, code, flags, || None, |_| Precedence::global_only())
}

/// Module 1 bound to TRK + YES.
fn with_shortcut() -> (Shortcuts, FakeCore, Modules) {
    bound(&[(1, TRK, YES)])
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
    // another pair of the second module is no clash
    let (mut s, core, mut m) = bound(&[(1, TRK, YES), (2, TRK, YES), (2, TRK, OTHER)]);
    assert_eq!(s.bindings().count(), 3);
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_YES, 0);
    key(&mut s, &core, C_YES, RELEASE);
    assert_eq!(log(&core), ["on0", "off0"]);
    assert!(calls_of(&core, 2).is_empty());
    unload(&mut s, &core, &mut m, 1);
    key(&mut s, &core, C_YES, 0);
    assert_eq!(
        calls_of(&core, 2),
        ["on0"],
        "the clashed binding is live when its keeper is gone"
    );
}

#[test]
fn a_binding_needs_its_first_key_held() {
    let (mut s, core, _m) = with_shortcut();
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Pass);
    key(&mut s, &core, C_TRK, 0);
    assert_eq!(key(&mut s, &core, C_OTHER, 0), Verdict::Pass);
    assert!(core.fired().is_empty());
}

#[test]
fn holding_the_first_key_and_pressing_the_second_calls_on_then_off_on_release() {
    let (mut s, core, _m) = with_shortcut();
    // the first key is never swallowed
    assert_eq!(key(&mut s, &core, C_TRK, 0), Verdict::Pass);
    assert!(log(&core).is_empty());
    // the second key completes the binding and is swallowed
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Swallow);
    assert_eq!(log(&core), ["on0"]);
    assert!(s.active().is_some());
    // its repeats and its release are swallowed, and the release calls `off`
    assert_eq!(key(&mut s, &core, C_YES, REPEAT), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0", "off0"]);
    assert!(s.active().is_none());
    // releasing the first key afterwards passes and calls nothing
    assert_eq!(key(&mut s, &core, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0", "off0"]);
}

#[test]
fn the_ui_pass_fires_through_the_core_and_the_key_hook_fires_nothing() {
    let (mut s, core, _m) = bound(&[(7, TRK, YES)]);
    event(&mut s, C_TRK, 0);
    event(&mut s, C_YES, 0);
    event(&mut s, C_YES, RELEASE);
    assert!(core.fired().is_empty(), "the key hook runs no module code");
    pass(&mut s, &core, tick_phase::EARLY);
    let a = target(7, &format!("a{YES}"));
    assert_eq!(core.fired(), [(a, 0, true), (a, 0, false)]);
}

/// TRK + YES pressed and released, then the UI pass.
fn press_and_release(s: &mut Shortcuts, core: &FakeCore) {
    event(s, C_TRK, 0);
    event(s, C_YES, 0);
    event(s, C_YES, RELEASE);
    pass(s, core, tick_phase::EARLY);
}

#[test]
fn a_call_for_a_module_that_is_unloaded_is_not_fired() {
    let (mut s, core, mut m) = bound(&[(5, TRK, YES)]);
    event(&mut s, C_TRK, 0);
    event(&mut s, C_YES, 0);
    m.unload(&core, 5);
    pass(&mut s, &core, tick_phase::EARLY);
    assert!(core.fired().is_empty());
}

#[test]
fn a_call_for_a_module_whose_record_was_loaded_again_is_not_fired() {
    let (mut s, core, mut m) = bound(&[(5, TRK, YES)]);
    event(&mut s, C_TRK, 0);
    event(&mut s, C_YES, 0);
    // the module unloads and the same file takes its record again: the same target, another load
    load(&mut m, &core, &[(5, TRK, YES)]);
    pass(&mut s, &core, tick_phase::EARLY);
    assert!(
        core.fired().is_empty(),
        "the earlier load's press did not run in the new one"
    );
    press_and_release(&mut s, &core);
    assert_eq!(calls_of(&core, 5), ["on0", "off0"]);
}

#[test]
fn releasing_the_first_key_first_calls_off_once_and_the_second_keys_release_changes_nothing() {
    let (mut s, core, _m) = with_shortcut();
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_YES, 0);
    assert_eq!(key(&mut s, &core, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0", "off0"]);
    // the release of the second key is core/input's (it follows the receiver of its press): nothing here changes
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0", "off0"]);
    // a later plain press of the second key is not a swallowed one
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
}

#[test]
fn other_keys_pass_while_a_binding_is_active_and_the_first_keys_repeat_passes() {
    let (mut s, core, _m) = with_shortcut();
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_YES, 0);
    // a trig key under the first key selects a track as stock, and it does not end the binding
    assert_eq!(key(&mut s, &core, C_TRIG1, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_TRIG1, RELEASE), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_TRK, REPEAT), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_OTHER, 0), Verdict::Pass);
    assert_eq!(log(&core), ["on0"]);
    assert!(s.active().is_some());
}

#[test]
fn the_second_key_alone_or_before_the_first_key_does_nothing() {
    let (mut s, core, _m) = with_shortcut();
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_TRK, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
    assert!(log(&core).is_empty() && s.active().is_none());
}

#[test]
fn a_panel_code_without_a_logical_key_passes() {
    let (mut s, core, _m) = with_shortcut();
    assert_eq!(key(&mut s, &core, 99, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &core, 0, 0), Verdict::Pass);
    assert!(log(&core).is_empty());
}

#[test]
fn a_group_the_device_lacks_leaves_the_shortcut_inactive() {
    let (mut s, core, _m) = bound(&[(1, TRK, KEY_GROUP_BASE + 40)]);
    key(&mut s, &core, C_TRK, 0);
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Pass);
    assert!(core.fired().is_empty() && s.active().is_none());
}

#[test]
fn unloading_the_module_of_the_active_binding_ends_it_without_off() {
    let (mut s, core, mut m) = with_shortcut();
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_YES, 0);
    unload(&mut s, &core, &mut m, 1);
    assert!(s.active().is_none() && s.bindings().count() == 0);
    assert_eq!(log(&core), ["on0"], "the module's code is gone: no `off`");
    // the key state stays (the keys are still down): the second key's release passes, as core/input routes it
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
    // the first key is still held: a binding that a module adds now completes with it
    load(&mut m, &core, &[(2, TRK, YES)]);
    s.refresh(&core);
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Swallow);
    assert_eq!(calls_of(&core, 2), ["on0"]);
    // nothing is bound once that module is gone too
    unload(&mut s, &core, &mut m, 2);
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Pass);
}

#[test]
fn a_binding_that_is_active_is_not_ended_by_another_module_leaving() {
    let (mut s, core, mut m) = bound(&[(1, TRK, YES), (2, TRK, OTHER)]);
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_YES, 0);
    unload(&mut s, &core, &mut m, 2);
    assert!(s.active().is_some_and(|b| b.owner == 1));
    key(&mut s, &core, C_YES, RELEASE);
    assert_eq!(log(&core), ["on0", "off0"]);
}

#[test]
fn only_one_binding_is_active_and_the_first_owner_of_a_pair_is_the_one_called() {
    let (mut s, core, _m) = bound(&[(1, TRK, YES), (2, TRK, YES), (2, TRK, OTHER)]);
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_YES, 0);
    assert_eq!(log(&core), ["on0"]);
    // the second owner's binding of the same pair is clashed, and a second combination while the first is active passes
    assert_eq!(key(&mut s, &core, C_OTHER, 0), Verdict::Pass);
    assert!(calls_of(&core, 2).is_empty());
}

#[test]
fn start_makes_an_owner_with_nothing_bound_held_or_queued() {
    let _g = dkrt_test_support::contract::locked();
    let mut core = support::core_with_table();
    core.device = PANEL.id;
    let mut s = dkrt_test_support::start_boxed::<Shortcuts>(&core).unwrap();
    assert!(s.active().is_none() && s.bindings().count() == 0 && s.pending() == 0);
    let mut m = Modules::default();
    load(&mut m, &core, &[(1, TRK, YES)]);
    s.refresh(&core);
    assert_eq!(
        key(&mut s, &core, C_YES, 0),
        Verdict::Pass,
        "the second key alone passes: no key is held"
    );
    assert!(s.active().is_none());
    key(&mut s, &core, C_YES, RELEASE);
    key(&mut s, &core, C_TRK, 0);
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Swallow);
    assert_eq!(log(&core), ["on0"]);
}

#[test]
fn the_hook_runs_no_module_code_the_ui_pass_makes_the_calls_in_order() {
    let (mut s, core, _m) = with_shortcut();
    assert_eq!(event(&mut s, C_TRK, 0), Verdict::Pass);
    assert_eq!(event(&mut s, C_YES, 0), Verdict::Swallow);
    assert!(log(&core).is_empty(), "on_key called no module code");
    assert_eq!(s.pending(), 1);
    // a fast tap: the release comes before the UI pass; on is still called before off
    assert_eq!(event(&mut s, C_YES, RELEASE), Verdict::Pass);
    assert!(log(&core).is_empty());
    assert_eq!(s.pending(), 2);
    pass(&mut s, &core, tick_phase::EARLY);
    assert_eq!(log(&core), ["on0", "off0"]);
    assert_eq!(s.pending(), 0);
    pass(&mut s, &core, tick_phase::EARLY);
    assert_eq!(log(&core), ["on0", "off0"], "each call is made once");
}

#[test]
fn an_unload_drops_the_calls_of_that_module_that_wait() {
    let (mut s, core, mut m) = bound(&[(1, TRK, YES), (2, TRK, OTHER)]);
    event(&mut s, C_TRK, 0);
    event(&mut s, C_YES, 0);
    event(&mut s, C_YES, RELEASE);
    event(&mut s, C_OTHER, 0);
    assert_eq!(s.pending(), 3);
    m.unload(&core, 1);
    pass(&mut s, &core, tick_phase::EARLY);
    assert!(
        log(&core).is_empty(),
        "module 1's code is gone: nothing of it runs"
    );
    assert_eq!(calls_of(&core, 2), ["on0"]);
}

#[test]
fn a_press_with_the_repeat_flag_of_a_held_trigger_calls_on_once() {
    let (mut s, core, _m) = with_shortcut();
    key(&mut s, &core, C_TRK, 0);
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Swallow);
    assert_eq!(key(&mut s, &core, C_YES, REPEAT), Verdict::Pass);
    assert_eq!(log(&core), ["on0"]);
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0", "off0"]);
}

#[test]
fn a_new_down_of_a_key_whose_release_never_came_starts_again_from_the_true_state() {
    // the release of the trigger was skipped (a masked event): its next press is a new down, not a repeat, so the chord fires again and the hold's state is as the events say
    let (mut s, core, _m) = with_shortcut();
    key(&mut s, &core, C_TRK, 0);
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Swallow);
    assert_eq!(
        key(&mut s, &core, C_YES, 0),
        Verdict::Swallow,
        "no release in between: the press is a new down"
    );
    assert_eq!(
        log(&core),
        ["on0", "off0", "on0"],
        "the earlier press is over first, so every on has its off"
    );
}

#[test]
fn the_hold_keys_release_reaches_the_service_so_the_next_trigger_does_not_fire_from_a_stale_hold() {
    // core/input offers every event to every subscriber: the hold's release is seen even when the trigger's page is open and a view took the release in the old design
    let (mut s, core, _m) = with_shortcut();
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_YES, 0);
    key(&mut s, &core, C_TRK, RELEASE);
    key(&mut s, &core, C_YES, RELEASE);
    assert!(!s_is_held(&mut s, &core));
    assert_eq!(log(&core), ["on0", "off0"]);
    assert_eq!(
        key(&mut s, &core, C_YES, 0),
        Verdict::Pass,
        "no hold: no chord"
    );
    assert_eq!(log(&core), ["on0", "off0"]);
}

fn s_is_held(s: &mut Shortcuts, core: &FakeCore) -> bool {
    // a trigger press with the hold up fires nothing: the binding is complete only when the hold is held
    let before = s.pending();
    let verdict = key(s, core, C_YES, 0);
    key(s, core, C_YES, RELEASE);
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
    let (mut s, core, _m) = with_shortcut();
    event(&mut s, C_TRK, 0);
    event(&mut s, C_YES, 0);
    event(&mut s, C_YES, RELEASE);
    assert_eq!(s.pending(), 2);
    for phase in [tick_phase::LATE, tick_phase::LAST] {
        pass(&mut s, &core, phase);
        assert!(log(&core).is_empty(), "phase {phase}: no call is made");
        assert_eq!(s.pending(), 2);
    }
    pass(&mut s, &core, tick_phase::EARLY);
    assert_eq!(
        log(&core),
        ["on0", "off0"],
        "on before off, as the events came"
    );
    assert_eq!(s.pending(), 0);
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
    assert_eq!((s.pending(), s.bindings().count(), s.revision()), (0, 0, 0));
    assert!(s.active().is_none());
}

/// A service reload while a swallowed key is held: the new owner never saw the press, so the release is the firmware's (`Pass`) and queues nothing. The module that bound the key is
/// down meanwhile (its `off` was dropped by `detach`, as for an unload).
#[test]
fn a_service_started_again_passes_the_release_of_a_key_it_never_saw_pressed_and_calls_nothing() {
    let _g = dkrt_test_support::contract::locked();
    let mut core = support::core_with_table();
    core.device = PANEL.id;
    let mut m = Modules::default();
    load(&mut m, &core, &[(1, TRK, YES)]);
    let mut s = dkrt_test_support::start_boxed::<Shortcuts>(&core).unwrap();
    s.refresh(&core);
    key(&mut s, &core, C_TRK, 0);
    assert_eq!(key(&mut s, &core, C_YES, 0), Verdict::Swallow);
    assert_eq!(log(&core), ["on0"]);
    drop(s);
    // the service stops: the table clears its row, and the new copy takes a row again
    core.tables()
        .vacate(dkrt_test_support::SERVICE_PACKAGE, true);
    let mut s = dkrt_test_support::start_boxed::<Shortcuts>(&core).unwrap();
    s.refresh(&core);
    assert!(s.active().is_none() && s.pending() == 0);
    assert_eq!(key(&mut s, &core, C_YES, RELEASE), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0"]);
}

/// Module 1 bound to TRK + the first key group of the device (the trig keys).
fn with_group() -> (Shortcuts, FakeCore, Modules) {
    bound(&[(1, TRK, KEY_GROUP_BASE + 1)])
}

#[test]
fn a_press_in_a_group_calls_on_with_its_index_and_off_when_it_is_released() {
    let (mut s, core, _m) = with_group();
    assert_eq!(key(&mut s, &core, C_TRK, 0), Verdict::Pass);
    assert_eq!(key(&mut s, &core, C_TRIG3, 0), Verdict::Swallow);
    assert_eq!(log(&core), ["on2"]);
    assert_eq!(key(&mut s, &core, C_TRIG3, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on2", "off2"]);
    assert_eq!(key(&mut s, &core, C_TRIG2, 0), Verdict::Swallow);
    assert_eq!(
        log(&core),
        ["on2", "off2", "on1"],
        "the next press of the group fires again"
    );
}

#[test]
fn while_the_hold_key_stays_down_each_press_in_the_group_fires_again_with_the_earlier_off_first() {
    let (mut s, core, _m) = with_group();
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_TRIG1, 0);
    // a second group key while the first is still down
    assert_eq!(key(&mut s, &core, C_TRIG2, 0), Verdict::Swallow);
    assert_eq!(log(&core), ["on0", "off0", "on1"]);
    // both releases are swallowed (the stock firmware saw neither press); only the latest key's release calls off
    assert_eq!(key(&mut s, &core, C_TRIG1, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0", "off0", "on1"]);
    assert_eq!(key(&mut s, &core, C_TRIG2, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on0", "off0", "on1", "off1"]);
    // the hold key is never swallowed
    assert_eq!(key(&mut s, &core, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(log(&core).len(), 4);
}

#[test]
fn releasing_the_hold_key_ends_the_active_group_press_with_its_index() {
    let (mut s, core, _m) = with_group();
    key(&mut s, &core, C_TRK, 0);
    key(&mut s, &core, C_TRIG2, 0);
    assert_eq!(key(&mut s, &core, C_TRK, RELEASE), Verdict::Pass);
    assert_eq!(log(&core), ["on1", "off1"]);
}

#[test]
fn a_key_outside_the_group_passes_and_a_group_press_needs_the_hold_key() {
    let (mut s, core, _m) = with_group();
    assert_eq!(key(&mut s, &core, C_TRIG1, 0), Verdict::Pass, "no hold key");
    key(&mut s, &core, C_TRIG1, RELEASE);
    key(&mut s, &core, C_TRK, 0);
    assert_eq!(
        key(&mut s, &core, C_OTHER, 0),
        Verdict::Pass,
        "not in the group"
    );
    assert!(log(&core).is_empty());
}

#[test]
fn a_group_and_a_single_key_of_it_clash_and_the_first_owner_keeps_the_keys() {
    let (s, _core, _m) = bound(&[
        (1, TRK, KEY_GROUP_BASE + 1),
        (2, TRK, TRIG1 + 1),
        (2, YES, TRIG1 + 1),
    ]);
    // another hold key shares no binding with the group
    let clashed: Vec<bool> = (0..3)
        .map(|i| s.bindings().get(i).unwrap().clashed)
        .collect();
    assert_eq!(clashed, [false, true, false]);
}
