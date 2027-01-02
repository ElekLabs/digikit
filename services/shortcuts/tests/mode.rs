//! Host tests of the key mode over the owner: what a key press decides while a mode is on, the order of the calls in the UI pass, and what ends the mode.
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::ALL;
use dkrt_abi::provider::{ConsumerId, Provider};
use dkrt_sdk::{keys, E_BUSY, E_CONTRACT, E_RANGE};
use dkrt_svc_shortcuts::chords::KeyFlags;
use dkrt_svc_shortcuts::module_calls::{begin_mode, end_mode, ModeKeyDecl};
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_svc_shortcuts::subscription::KeyRoutine;
use dkrt_test_support::FakeCore;

mod support;
use support::session::{core, key, tick};
use support::{act, FakeRoutine, Modules, Owner};

const PANEL: DeviceProfile = ALL[0];
const DOWN: u32 = 0;
const UP: u32 = KeyFlags::RELEASE;

// two different bodies, so that the two functions keep two addresses
unsafe extern "C" fn on(_: *mut u8, _: u32) {
    core::hint::black_box("on");
}
unsafe extern "C" fn off(_: *mut u8, _: u32) {
    core::hint::black_box("off");
}

fn decl(key: u32) -> ModeKeyDecl {
    ModeKeyDecl {
        size: core::mem::size_of::<ModeKeyDecl>() as u32,
        key,
        on: Some(on),
        off: Some(off),
    }
}

/// The service with the bindings TRK + YES and YES + TRIG1 of module 1, which begins a mode with YES and NO.
fn editing() -> (Owner, FakeCore) {
    let core = core(&PANEL);
    let mut modules = Modules::default();
    let acts = [
        act("mute", keys::TRK, keys::YES),
        act("set", keys::YES, keys::TRIG1),
    ];
    modules.load(&core, 1, &acts);
    let mut s = Owner::new();
    s.refresh(&core);
    FakeRoutine::show_main_page(true);
    assert_eq!(begin(&core, 1, &[decl(keys::YES), decl(keys::NO)]), Ok(()));
    (s, core)
}

/// `dk_shortcuts_mode_begin` as module `owner` makes it.
fn begin(core: &FakeCore, owner: u8, table: &[ModeKeyDecl]) -> Result<(), i32> {
    core.source.set(owner);
    // SAFETY: a table of that many entries.
    let r = unsafe {
        begin_mode(
            core,
            FakeRoutine::mode(),
            table.as_ptr(),
            table.len() as u32,
            core::ptr::null_mut(),
        )
    };
    core.source.set(0);
    r
}

fn end(core: &FakeCore, owner: u8) {
    core.source.set(owner);
    end_mode(core, FakeRoutine::mode());
    core.source.set(0);
}

fn press(s: &mut Owner, core: &FakeCore, k: u32, flags: u32) -> Verdict {
    key(s, &PANEL, core, k, flags)
}

/// The mode's calls so far as `on<place>` and `off<place>`.
fn calls(core: &FakeCore) -> Vec<String> {
    let on_at = (on as *const ()).addr();
    core.module_calls
        .borrow()
        .iter()
        .map(|&(_, f, _, index)| format!("{}{index}", if f == on_at { "on" } else { "off" }))
        .collect()
}

#[test]
fn a_key_of_the_mode_is_taken_from_press_to_release_and_others_pass() {
    let (mut s, core) = editing();
    assert_eq!(press(&mut s, &core, keys::NO, DOWN), Verdict::Swallow);
    press(&mut s, &core, keys::NO, UP);
    assert_eq!(press(&mut s, &core, keys::TRIG1, DOWN), Verdict::Pass);
    assert_eq!(calls(&core), ["on1", "off1"]);
}

#[test]
fn a_binding_that_presses_a_key_of_the_mode_does_not_fire() {
    let (mut s, core) = editing();
    press(&mut s, &core, keys::TRK, DOWN);
    assert_eq!(press(&mut s, &core, keys::YES, DOWN), Verdict::Swallow);
    assert!(core.fired().is_empty());
    assert_eq!(calls(&core), ["on0"]);
}

#[test]
fn a_key_of_the_mode_is_still_the_hold_key_of_a_combination() {
    let (mut s, core) = editing();
    press(&mut s, &core, keys::YES, DOWN);
    assert_eq!(press(&mut s, &core, keys::TRIG1, DOWN), Verdict::Swallow);
    press(&mut s, &core, keys::TRIG1, UP);
    press(&mut s, &core, keys::YES, UP);
    let fired: Vec<bool> = core.fired().iter().map(|f| f.2).collect();
    assert_eq!(fired, [true, false]);
    assert_eq!(calls(&core), ["on0", "off0"]);
}

#[test]
fn with_something_over_the_main_page_the_keys_do_what_they_always_do() {
    let (mut s, core) = editing();
    FakeRoutine::show_main_page(false);
    assert_eq!(press(&mut s, &core, keys::NO, DOWN), Verdict::Pass);
    press(&mut s, &core, keys::NO, UP);
    press(&mut s, &core, keys::TRK, DOWN);
    assert_eq!(press(&mut s, &core, keys::YES, DOWN), Verdict::Swallow);
    assert_eq!(core.fired().len(), 1, "the global binding");
    assert!(calls(&core).is_empty());
}

#[test]
fn with_another_key_held_a_key_of_the_mode_is_the_firmwares() {
    let (mut s, core) = editing();
    for held in [keys::FUNC, keys::TRIG1] {
        FakeRoutine::hold_keys(&[PANEL.key_code(held), PANEL.key_code(keys::NO)]);
        press(&mut s, &core, held, DOWN);
        assert_eq!(press(&mut s, &core, keys::NO, DOWN), Verdict::Pass);
        press(&mut s, &core, keys::NO, UP);
        press(&mut s, &core, held, UP);
    }
    assert!(calls(&core).is_empty());
    // a key whose release the firmware did not send is not held: the firmware says so
    FakeRoutine::hold_keys(&[PANEL.key_code(keys::NO)]);
    press(&mut s, &core, keys::TRIG1, DOWN);
    assert_eq!(press(&mut s, &core, keys::NO, DOWN), Verdict::Swallow);
    press(&mut s, &core, keys::NO, UP);
    // the keys of the mode do not count: NO with YES held is still the mode's
    FakeRoutine::hold_keys(&[PANEL.key_code(keys::YES), PANEL.key_code(keys::NO)]);
    press(&mut s, &core, keys::YES, DOWN);
    assert_eq!(press(&mut s, &core, keys::NO, DOWN), Verdict::Swallow);
    FakeRoutine::hold_keys(&[]);
}

#[test]
fn the_mode_ends_with_its_end_call_and_when_its_module_goes() {
    let (mut s, core) = editing();
    assert_eq!(begin(&core, 2, &[decl(keys::NO)]), Err(E_BUSY));
    end(&core, 2);
    assert_eq!(FakeRoutine::mode().with(&core, |m| m.owner()), 1);
    end(&core, 1);
    assert_eq!(press(&mut s, &core, keys::NO, DOWN), Verdict::Pass);

    // an unload or a reload: the service hears the module go
    let (mut s, core) = editing();
    Provider::<FakeCore>::detach(&mut s, &core, ConsumerId::new(1));
    assert_eq!(press(&mut s, &core, keys::NO, DOWN), Verdict::Pass);
    tick(&mut s, &core);
    assert!(calls(&core).is_empty());
}

#[test]
fn a_table_of_another_shape_is_refused() {
    let core = core(&PANEL);
    let long = ModeKeyDecl {
        size: 4,
        ..decl(keys::NO)
    };
    assert_eq!(begin(&core, 1, &[long]), Err(E_CONTRACT));
    assert_eq!(begin(&core, 1, &[]), Err(E_RANGE));
    assert_eq!(FakeRoutine::mode().with(&core, |m| m.owner()), 0);
}
