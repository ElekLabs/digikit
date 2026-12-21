//! The capture of the next chord (docs/plans/shortcuts.md 9.2): taken instead of fired, ended by one chord or a cancel, reported with its checks. Driven as a page drives it: the
//! `Command` part starts it, key events go through `on_key`, the `Query` part reads it.
mod support;

use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::ALL;
use dkrt_abi::provider::{Command, ConsumerId, Provider, Query};
use dkrt_sdk::keys;
use dkrt_sdk::shortcuts::action_kind;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND};
use dkrt_svc_shortcuts::actions::Action;
use dkrt_svc_shortcuts::bindings::{Binding, Clash};
use dkrt_svc_shortcuts::chords::{KeyFlags, Precedence, Verdict};
use dkrt_svc_shortcuts::command::{C_CANCEL_CAPTURE, C_CAPTURE_NEXT};
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;
use dkrt_svc_shortcuts::query::{CaptureReply, Q_CAPTURE};
use dkrt_test_support::FakeCore;
use support::{core_with_table, Owner};

const TRK: u8 = keys::TRK as u8;
const YES: u8 = keys::YES as u8;
const NO: u8 = keys::NO as u8;
const FUNC: u8 = keys::FUNC as u8;
const TRIG1: u8 = keys::TRIG1 as u8;
const RELEASE: u32 = KeyFlags::RELEASE;

/// The device the `FakeCore` is: its real keys and groups.
fn panel() -> DeviceProfile {
    ALL[0]
}

/// The panel code of the logical key `key` on it.
fn code(key: u8) -> u32 {
    panel().key_code(u32::from(key))
}

/// A core on the device of `panel`, with the service's table.
fn core() -> FakeCore {
    let mut core = core_with_table();
    core.device = panel().id;
    core
}

unsafe extern "C" fn nothing(_arg: *mut u8, _index: u32) {}

fn loaded() -> FakeCore {
    let core = FakeCore::new();
    for owner in 1..=4 {
        core.load_module(owner, b"test/module");
    }
    core
}

fn id(name: &str) -> u32 {
    dkrt_abi::provider::name_hash(name)
}

/// The action `name` of module `owner`, bound to hold `keys[0]` and press `keys[1]` (a group of `count` keys), with callbacks that would queue a call if the chord fired.
fn declare(s: &mut Owner, owner: u8, name: &str, keys: [u8; 2], count: u8) {
    let on = unsafe { ModuleCallback::of(&loaded(), owner, nothing, core::ptr::null_mut()) };
    s.actions_mut()
        .register(Action::of(
            owner,
            id(name),
            name.as_bytes(),
            u32::from(action_kind::TRIGGER),
            (0, 0),
            on,
            None,
        ))
        .unwrap();
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = KeyPair::new(keys[0], KeyRange::new(keys[1], count));
    b.action = id(name);
    b.on = on;
    s.bindings_mut().bind(b);
}

/// An action nothing is bound to.
fn declare_unbound(s: &mut Owner, owner: u8, name: &str) {
    s.actions_mut()
        .register(Action::of(
            owner,
            id(name),
            name.as_bytes(),
            u32::from(action_kind::TRIGGER),
            (0, 0),
            None,
            None,
        ))
        .unwrap();
}

fn request(owner: u8, name: &str) -> [u8; 8] {
    let mut r = [0u8; 8];
    r[0] = owner;
    r[4..].copy_from_slice(&id(name).to_be_bytes());
    r
}

fn start(s: &mut Owner, core: &FakeCore, owner: u8, name: &str) {
    assert_eq!(
        s.command(core, C_CAPTURE_NEXT, &request(owner, name), &mut []),
        Ok(0)
    );
}

fn state(s: &Owner, core: &FakeCore) -> CaptureReply {
    let mut reply = [0u8; 32];
    let n = s.query(core, Q_CAPTURE, &[], &mut reply).unwrap();
    CaptureReply::parse(&reply[..n]).unwrap()
}

fn down(s: &mut Owner, key: u8) -> Verdict {
    s.on_key(
        &panel(),
        code(key),
        0,
        || None,
        |_| Precedence::global_only(),
    )
}

fn up(s: &mut Owner, key: u8) {
    s.on_key(
        &panel(),
        code(key),
        RELEASE,
        || None,
        |_| Precedence::global_only(),
    );
}

#[test]
fn the_next_chord_is_reported_and_not_fired_and_only_one_chord_is_taken() {
    let core = core();
    let mut s = Owner::new();
    declare(&mut s, 1, "bound", [TRK, YES], 1);
    declare_unbound(&mut s, 2, "wanted");
    start(&mut s, &core, 2, "wanted");
    assert_eq!(state(&s, &core).phase, 1);
    // the chord of a binding: swallowed, nothing is queued for the module, and the page reads it
    assert_eq!(down(&mut s, TRK), Verdict::Swallow);
    assert_eq!(down(&mut s, YES), Verdict::Swallow);
    assert_eq!(s.pending(), 0, "the binding did not fire");
    let taken = state(&s, &core);
    assert_eq!(
        (taken.phase, taken.owner, taken.action),
        (2, 2, id("wanted"))
    );
    assert_eq!(
        (taken.hold, taken.press_first, taken.press_count),
        (u16::from(TRK), u16::from(YES), 1)
    );
    assert_eq!(
        taken.clash,
        Some(Clash {
            owner: 1,
            action: id("bound")
        }),
        "the chord is the binding of another action"
    );
    // one chord only: the same keys fire the binding again
    up(&mut s, YES);
    up(&mut s, TRK);
    down(&mut s, TRK);
    assert_eq!(down(&mut s, YES), Verdict::Swallow);
    assert_eq!(s.pending(), 1, "the capture is over, the binding fires");
}

#[test]
fn no_cancels_the_capture_and_nothing_fires() {
    let core = core();
    let mut s = Owner::new();
    declare(&mut s, 1, "bound", [TRK, YES], 1);
    declare_unbound(&mut s, 2, "wanted");
    start(&mut s, &core, 2, "wanted");
    down(&mut s, TRK);
    assert_eq!(down(&mut s, NO), Verdict::Swallow);
    let ended = state(&s, &core);
    assert_eq!((ended.phase, ended.hold, ended.press_count), (3, 0, 0));
    assert_eq!(s.pending(), 0);
    // the page frees the capture; keys are the bindings' again
    s.command(&core, C_CANCEL_CAPTURE, &[], &mut []).unwrap();
    assert_eq!(state(&s, &core).phase, 0);
    up(&mut s, NO);
    up(&mut s, TRK);
    down(&mut s, TRK);
    down(&mut s, YES);
    assert_eq!(s.pending(), 1);
}

#[test]
fn starting_and_cancelling_are_safe_to_repeat() {
    let core = core();
    let mut s = Owner::new();
    declare_unbound(&mut s, 2, "wanted");
    start(&mut s, &core, 2, "wanted");
    down(&mut s, TRK);
    // the page asks again while the user holds the first key: the capture goes on
    start(&mut s, &core, 2, "wanted");
    down(&mut s, YES);
    assert_eq!(
        (state(&s, &core).phase, state(&s, &core).press_first),
        (2, u16::from(YES))
    );
    for _ in 0..2 {
        assert_eq!(s.command(&core, C_CANCEL_CAPTURE, &[], &mut []), Ok(0));
        assert_eq!(state(&s, &core).phase, 0);
    }
}

#[test]
fn a_command_that_is_refused_leaves_the_capture_as_it_was() {
    let core = core();
    let mut s = Owner::new();
    declare_unbound(&mut s, 2, "wanted");
    start(&mut s, &core, 2, "wanted");
    let waiting = state(&s, &core);
    assert_eq!(
        s.command(&core, C_CAPTURE_NEXT, &request(2, "unknown"), &mut []),
        Err(E_NOT_FOUND)
    );
    assert_eq!(
        s.command(&core, C_CAPTURE_NEXT, &request(3, "wanted"), &mut []),
        Err(E_NOT_FOUND),
        "another module's action"
    );
    assert_eq!(
        s.command(&core, C_CAPTURE_NEXT, &[0; 3], &mut []),
        Err(E_CONTRACT)
    );
    assert_eq!(s.command(&core, 0x7fff, &[], &mut []), Err(E_NOT_FOUND));
    assert_eq!(state(&s, &core), waiting);
}

#[test]
fn the_press_of_a_group_action_is_the_device_group_of_the_key() {
    let core = core();
    let mut s = Owner::new();
    declare(&mut s, 1, "pads", [FUNC, TRIG1], 4);
    start(&mut s, &core, 1, "pads");
    down(&mut s, TRK);
    // a key that is in no group is no press of a group chord: the capture waits for one
    down(&mut s, YES);
    assert_eq!(state(&s, &core).phase, 1);
    down(&mut s, TRIG1 + 2);
    let group = panel()
        .key_groups
        .iter()
        .find(|g| g.first <= TRIG1 + 2 && TRIG1 + 2 < g.first + g.count)
        .unwrap();
    let taken = state(&s, &core);
    assert_eq!(
        (
            taken.phase,
            taken.hold,
            taken.press_first,
            taken.press_count
        ),
        (2, u16::from(TRK), u16::from(group.first), group.count)
    );
}

#[test]
fn the_chord_of_the_action_itself_is_no_clash_and_a_key_the_device_lacks_is_marked() {
    let core = core();
    let mut s = Owner::new();
    declare(&mut s, 1, "mine", [TRK, YES], 1);
    start(&mut s, &core, 1, "mine");
    down(&mut s, TRK);
    down(&mut s, YES);
    let same = state(&s, &core);
    assert_eq!((same.phase, same.clash, same.inactive), (2, None, false));
    // a chord that names a key the panel does not have cannot come from the panel, so it is the check that sees it
    let mut without_yes = panel();
    without_yes.key_codes[usize::from(YES)] = 0;
    let found = s.bindings().check(
        Some(&without_yes),
        KeyPair::new(TRK, KeyRange::single(YES)),
        1,
        id("mine"),
        0,
    );
    assert!(found.inactive && found.clash.is_none());
}

#[test]
fn a_module_that_unloads_ends_the_capture_for_its_action() {
    let core = core();
    let mut s = Owner::new();
    declare_unbound(&mut s, 2, "wanted");
    start(&mut s, &core, 2, "wanted");
    down(&mut s, TRK);
    down(&mut s, YES);
    assert_eq!(state(&s, &core).phase, 2);
    Provider::detach(&mut s, &core, ConsumerId::new(2));
    assert_eq!(
        state(&s, &core).phase,
        0,
        "the result is for an action that is gone"
    );
    // another module's unload leaves a waiting capture alone
    declare_unbound(&mut s, 3, "other");
    start(&mut s, &core, 3, "other");
    Provider::detach(&mut s, &core, ConsumerId::new(2));
    assert_eq!(state(&s, &core).phase, 1);
}
