//! The capture of the next chord (docs/plans/shortcuts.md 9.2): taken instead of fired, ended by one chord or a cancel, reported with its checks. Driven as a page drives it: the
//! `Command` part starts it, key events go through `on_key`, the `Query` part reads it.
mod support;

use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::{ALL, KEY_GROUP_BASE};
use dkrt_abi::provider::{Command, Query};
use dkrt_sdk::keys;
use dkrt_sdk::{E_CONTEXT, E_CONTRACT, E_NOT_FOUND};
use dkrt_svc_shortcuts::bindings::Clash;
use dkrt_svc_shortcuts::chords::{KeyFlags, Precedence, Verdict};
use dkrt_svc_shortcuts::command::{C_CANCEL_CAPTURE, C_CAPTURE_NEXT};
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::query::{CaptureReply, Q_CAPTURE};
use dkrt_svc_shortcuts::subscription::KeyRoutine;
use dkrt_test_support::FakeCore;
use support::{act, core_with_table, unbound, Act, FakeRoutine, Modules, Owner};

const PAGE: &str = "colours";

const TRK: u8 = keys::TRK as u8;
const YES: u8 = keys::YES as u8;
const NO: u8 = keys::NO as u8;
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

fn id(name: &str) -> u32 {
    dkrt_abi::provider::name_hash(name)
}

/// The module `owner` is loaded with these actions, and the service reads its table.
fn declare(m: &mut Modules, s: &mut Owner, core: &FakeCore, owner: u8, acts: &[Act]) {
    m.load(core, owner, acts);
    s.refresh(core);
}

/// The service and the loaded modules on a core: module 1 has `bound` on TRK + YES, module 2 `wanted` with no keys.
fn started(core: &FakeCore) -> (Owner, Modules) {
    let (mut s, mut m) = (Owner::new(), Modules::default());
    let bound = act("bound", u32::from(TRK), u32::from(YES));
    declare(&mut m, &mut s, core, 1, &[bound]);
    declare(&mut m, &mut s, core, 2, &[unbound("wanted")]);
    (s, m)
}

fn request(owner: u8, name: &str) -> [u8; 8] {
    let mut r = [0u8; 8];
    r[0] = owner;
    r[4..].copy_from_slice(&id(name).to_be_bytes());
    r
}

/// The page `PAGE` of module `module` is on top (core/ui's answer from now on).
fn page_on_top(module: u8) {
    FakeRoutine::answer(Some(TopPage::new(
        support::owner(module),
        id(PAGE),
        0,
        0,
        false,
    )));
}

/// What the service asks core/ui at a key press.
fn top() -> Option<TopPage> {
    FakeRoutine::top_page(&FakeCore::new())
}

/// A page asks for the next chord of an action: it is on top, as it is when it asks.
fn start(s: &mut Owner, core: &FakeCore, owner: u8, name: &str) {
    page_on_top(owner);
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
    s.on_key(&panel(), code(key), 0, top, |_| Precedence::global_only())
}

fn up(s: &mut Owner, key: u8) {
    s.on_key(&panel(), code(key), RELEASE, top, |_| {
        Precedence::global_only()
    });
}

#[test]
fn the_next_chord_is_reported_and_not_fired_and_only_one_chord_is_taken() {
    let core = core();
    let (mut s, _m) = started(&core);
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
    let (mut s, _m) = started(&core);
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
    let (mut s, _m) = started(&core);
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
    let (mut s, _m) = started(&core);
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
fn the_chord_of_the_action_itself_is_no_clash_and_a_key_the_device_lacks_is_marked() {
    let core = core();
    let (mut s, mut m) = (Owner::new(), Modules::default());
    let mine = act("mine", u32::from(TRK), u32::from(YES));
    declare(&mut m, &mut s, &core, 1, &[mine]);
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
fn an_action_whose_declared_binding_is_a_group_is_captured_as_a_group() {
    let core = core();
    let (mut s, mut m) = (Owner::new(), Modules::default());
    let pads = act("pads", u32::from(TRK), KEY_GROUP_BASE + 1);
    declare(&mut m, &mut s, &core, 1, &[pads, unbound("single")]);
    start(&mut s, &core, 1, "pads");
    down(&mut s, TRK);
    down(&mut s, TRIG1 + 2);
    assert!(state(&s, &core).press_count > 1);
    // the source a saved binding keeps names the group, as the module's declaration did
    let group = (KEY_GROUP_BASE as u16 + 1).to_be_bytes();
    assert_eq!(state(&s, &core).source, [0, TRK, group[0], group[1]]);
    start(&mut s, &core, 1, "single");
    down(&mut s, TRK);
    down(&mut s, TRIG1 + 2);
    assert_eq!(state(&s, &core).press_count, 1);
}

#[test]
fn a_capture_is_refused_when_no_page_is_on_top() {
    let core = core();
    let (mut s, _m) = started(&core);
    FakeRoutine::answer(None);
    assert_eq!(
        s.command(&core, C_CAPTURE_NEXT, &request(2, "wanted"), &mut []),
        Err(E_CONTEXT)
    );
    assert_eq!(state(&s, &core).phase, 0);
}

#[test]
fn a_capture_goes_on_while_its_page_is_on_top() {
    let core = core();
    let (mut s, _m) = started(&core);
    start(&mut s, &core, 2, "wanted");
    down(&mut s, TRK);
    assert_eq!(down(&mut s, YES), Verdict::Swallow);
    assert_eq!(state(&s, &core).phase, 2);
}

#[test]
fn a_capture_ends_when_its_page_closes_and_the_next_key_is_not_swallowed() {
    let core = core();
    let (mut s, _m) = started(&core);
    start(&mut s, &core, 2, "wanted");
    down(&mut s, TRK);
    // the page closes (a stock view is on top): the key is the bindings' again
    FakeRoutine::answer(None);
    assert_eq!(
        down(&mut s, YES),
        Verdict::Swallow,
        "the binding of TRK+YES claims it"
    );
    assert_eq!(s.pending(), 1, "and fires");
    assert_eq!(state(&s, &core).phase, 0);
    assert_eq!(down(&mut s, TRIG1), Verdict::Pass);
}

#[test]
fn a_capture_ends_when_another_page_covers_its_page() {
    let core = core();
    let (mut s, _m) = started(&core);
    start(&mut s, &core, 2, "wanted");
    // another module's page, and another page of the same module
    FakeRoutine::answer(Some(TopPage::new(support::owner(3), id(PAGE), 0, 0, false)));
    assert_eq!(down(&mut s, TRIG1), Verdict::Pass);
    assert_eq!(state(&s, &core).phase, 0);
    start(&mut s, &core, 2, "wanted");
    FakeRoutine::answer(Some(TopPage::new(
        support::owner(2),
        id("other"),
        0,
        0,
        false,
    )));
    assert_eq!(down(&mut s, TRIG1), Verdict::Pass);
    assert_eq!(state(&s, &core).phase, 0);
}
