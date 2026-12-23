//! Page-scoped shortcuts: what may fire at a press when a module page is on top, covered, modal, or has a focused control with chords (docs/plans/shortcuts.md 8.6a, 8.8a, 8.8c). The service reads the module's
//! tables, asks core/ui for the page on top (the fake routine answers) and decides at the press.
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::ALL;
use dkrt_abi::provider::{Command, Query};
use dkrt_sdk::input::{INPUT_ENCODER, INPUT_FLAG_DOWN, INPUT_FLAG_FUNC, INPUT_KEY};
use dkrt_sdk::keys::{DOWN, FUNC, PAGE, TRIG1, TRK, YES};
use dkrt_sdk::logk;
use dkrt_svc_shortcuts::chords::KeyFlags;
use dkrt_svc_shortcuts::command::C_CAPTURE_NEXT;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::query::{CaptureReply, Q_CAPTURE};
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_test_support::{FakeCore, ServiceCall};

mod support;
use support::declared::{
    binding, entry, header_in, id, put32, scoped, trigger, Act, Bind, Image, BASE,
};
use support::owner;
use support::session::{attach, core, detach, key};
use support::FakeRoutine;
use support::Owner as Shortcuts;

/// The device of the tests: the first profile that has the keys used.
fn device() -> DeviceProfile {
    ALL.iter()
        .copied()
        .find(|p| [TRK, PAGE, YES, TRIG1].iter().all(|&k| p.key_code(k) != 0))
        .unwrap()
}

const PAGE_ID: &str = "the-page";
/// The address of the chord list of the page (inside the module's memory).
const CHORDS: u32 = BASE + 0x3000;

/// One action of a module: its name, the page it is for (`None`: global), the keys of its binding and the address of its `on`.
struct Spec(&'static str, Option<&'static str>, u32, u16, u32);

/// Module `sel` (loaded as `owner`) declares the actions of `specs`, each with a default binding, as entries of 44 bytes.
fn module(core: &FakeCore, sel: u32, specs: &[Spec]) {
    let image = Image {
        action_stride: 44,
        ..Image::at(BASE)
    };
    let at = 0x100 + 0x100 * sel;
    let acts: Vec<Act> = specs
        .iter()
        .enumerate()
        .map(|(i, Spec(name, page, ..))| {
            let act = trigger(name, at + 44 * i as u32);
            match page {
                Some(page) => scoped(act, page),
                None => act,
            }
        })
        .collect();
    let binds: Vec<Bind> = specs
        .iter()
        .map(|Spec(name, _, hold, press, _)| binding(name, at + 0x80 + 0x40, *hold as u8, *press))
        .collect();
    header_in(core, &image, sel, &acts, &binds);
    for (i, Spec(.., on)) in specs.iter().enumerate() {
        entry(core, at + 44 * i as u32, 44, *on, *on + 0x10, 0x55);
    }
}

/// The page `PAGE_ID` of module `owner` is on top, with these chords of its focused control (each: kind, control, group, set, clear).
fn page_on_top(module: u8, modal: bool, chords: &[[u32; 5]]) -> Option<TopPage> {
    Some(TopPage::new(
        owner(module),
        id(PAGE_ID),
        if chords.is_empty() { 0 } else { CHORDS },
        chords.len() as u32,
        modal,
    ))
}

fn write_chords(core: &FakeCore, chords: &[[u32; 5]]) {
    for (i, chord) in chords.iter().enumerate() {
        for (j, word) in chord.iter().enumerate() {
            put32(core, CHORDS + 20 * i as u32 + 4 * j as u32, *word);
        }
    }
}

/// Presses `hold` then `press`, and releases both: the `on` addresses that ran, in order, and the verdict of the press.
fn press(
    s: &mut Shortcuts,
    p: &DeviceProfile,
    core: &FakeCore,
    hold: u32,
    press: u32,
) -> (Vec<u32>, Verdict) {
    core.module_calls.borrow_mut().clear();
    key(s, p, core, hold, 0);
    let verdict = key(s, p, core, press, 0);
    key(s, p, core, press, KeyFlags::RELEASE);
    key(s, p, core, hold, KeyFlags::RELEASE);
    let ran = core
        .module_calls
        .borrow()
        .iter()
        .map(|c| c.1 as u32)
        .filter(|a| a % 0x100 == 0)
        .collect();
    (ran, verdict)
}

const GLOBAL_ON: u32 = 0x7000;
const PAGE_ON: u32 = 0x7800;

/// Module 1 has a global action and module 2 a page action, both on TRK + PAGE; both attached.
fn both() -> (DeviceProfile, FakeCore, Shortcuts) {
    let p = device();
    let core = core(&p);
    let mut s = Shortcuts::new();
    module(
        &core,
        0,
        &[Spec("global", None, TRK, PAGE as u16, GLOBAL_ON)],
    );
    module(
        &core,
        1,
        &[Spec("local", Some(PAGE_ID), TRK, PAGE as u16, PAGE_ON)],
    );
    attach(&mut s, &core, 0, 1).unwrap();
    attach(&mut s, &core, 1, 2).unwrap();
    (p, core, s)
}

#[test]
fn a_page_shortcut_fires_only_while_its_page_is_on_top() {
    let (p, core, mut s) = both();
    FakeRoutine::answer(page_on_top(2, false, &[]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE),
        (vec![PAGE_ON], Verdict::Swallow)
    );
    // no module page is on top (closed, covered by a stock view, still opening)
    FakeRoutine::answer(None);
    let (ran, _) = press(&mut s, &p, &core, TRK, PAGE);
    assert_eq!(
        ran,
        [GLOBAL_ON],
        "only the global shortcut of the same keys"
    );
    // another module's page with the same id is not its page
    FakeRoutine::answer(page_on_top(1, false, &[]));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [GLOBAL_ON]);
    // another page of the same module
    FakeRoutine::answer(Some(TopPage::new(
        owner(2),
        id("another-page"),
        0,
        0,
        false,
    )));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [GLOBAL_ON]);
}

#[test]
fn a_page_shortcut_wins_the_keys_of_a_global_one_while_its_page_is_on_top() {
    let (p, core, mut s) = both();
    FakeRoutine::answer(page_on_top(2, false, &[]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE).0,
        [PAGE_ON],
        "not the global one"
    );
    FakeRoutine::answer(None);
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE).0,
        [GLOBAL_ON],
        "the global one is back"
    );
}

#[test]
fn a_page_that_is_modal_lets_no_shortcut_fire() {
    let (p, core, mut s) = both();
    FakeRoutine::answer(page_on_top(2, true, &[]));
    let (ran, verdict) = press(&mut s, &p, &core, TRK, PAGE);
    assert!(ran.is_empty());
    assert_eq!(
        verdict,
        Verdict::Pass,
        "the page's own handling sees the key"
    );
}

#[test]
fn a_chord_of_the_focused_control_wins_over_every_shortcut() {
    let (p, core, mut s) = both();
    let page_key = [INPUT_KEY, PAGE, 0, INPUT_FLAG_DOWN, 0];
    write_chords(&core, &[page_key]);
    FakeRoutine::answer(page_on_top(2, false, &[page_key]));
    let (ran, verdict) = press(&mut s, &p, &core, TRK, PAGE);
    assert!(
        ran.is_empty(),
        "the control takes the press: no page and no global shortcut"
    );
    assert_eq!(verdict, Verdict::Pass);
    // a chord of another key leaves the shortcuts alone
    let other = [INPUT_KEY, YES, 0, INPUT_FLAG_DOWN, 0];
    write_chords(&core, &[other]);
    FakeRoutine::answer(page_on_top(2, false, &[other]));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [PAGE_ON]);
    // so does a chord of the turn of an encoder with the number of the key
    let turn = [INPUT_ENCODER, PAGE, 0, 0, 0];
    write_chords(&core, &[turn]);
    FakeRoutine::answer(page_on_top(2, false, &[turn]));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [PAGE_ON]);
}

#[test]
fn a_capture_takes_the_chord_before_the_focused_control_s_chords() {
    let p = device();
    let core = core(&p);
    let mut s = Shortcuts::new();
    module(
        &core,
        0,
        &[Spec("global", None, FUNC, DOWN as u16, GLOBAL_ON)],
    );
    module(
        &core,
        1,
        &[Spec("local", Some(PAGE_ID), TRK, PAGE as u16, PAGE_ON)],
    );
    attach(&mut s, &core, 0, 1).unwrap();
    attach(&mut s, &core, 1, 2).unwrap();
    // a focused list that acts on FUNC + DOWN
    let list = [INPUT_KEY, DOWN, 0, INPUT_FLAG_DOWN | INPUT_FLAG_FUNC, 0];
    write_chords(&core, &[list]);
    FakeRoutine::answer(page_on_top(2, false, &[list]));
    let func_down = 1 << p.key_flags.press | 1 << p.key_flags.func;

    // no capture: the list gets the press, and no shortcut fires
    key(&mut s, &p, &core, FUNC, 0);
    assert_eq!(
        s.dispatch(&core, p.key_code(DOWN), func_down),
        Verdict::Pass
    );
    key(&mut s, &p, &core, DOWN, KeyFlags::RELEASE);
    key(&mut s, &p, &core, FUNC, KeyFlags::RELEASE);
    assert!(core.module_calls.borrow().is_empty());

    // capture armed: the press is swallowed, so the list never sees it, and the page reads the chord
    let mut request = [0u8; 8];
    request[0] = 2; // the module loaded as owner 2
    request[4..].copy_from_slice(&id("local").to_be_bytes());
    assert_eq!(s.command(&core, C_CAPTURE_NEXT, &request, &mut []), Ok(0));
    assert_eq!(key(&mut s, &p, &core, FUNC, 0), Verdict::Swallow);
    assert_eq!(
        s.dispatch(&core, p.key_code(DOWN), func_down),
        Verdict::Swallow
    );
    let mut reply = [0u8; 32];
    let n = s.query(&core, Q_CAPTURE, &[], &mut reply).unwrap();
    let taken = CaptureReply::parse(&reply[..n]).unwrap();
    assert_eq!(
        (taken.phase, taken.hold, taken.press_first),
        (2, FUNC as u16, DOWN as u16)
    );
    assert!(core.module_calls.borrow().is_empty());
}

#[test]
fn a_chord_names_the_flags_of_the_event_it_takes() {
    let (p, core, mut s) = both();
    // a chord of the release of the key (down clear) is not a press
    let release = [INPUT_KEY, PAGE, 0, 0, INPUT_FLAG_DOWN];
    write_chords(&core, &[release]);
    FakeRoutine::answer(page_on_top(2, false, &[release]));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [PAGE_ON]);
    // a chord that needs FUNC held takes the press with FUNC and not without
    let with_func = [INPUT_KEY, PAGE, 0, INPUT_FLAG_DOWN | INPUT_FLAG_FUNC, 0];
    write_chords(&core, &[with_func]);
    FakeRoutine::answer(page_on_top(2, false, &[with_func]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE).0,
        [PAGE_ON],
        "FUNC is not held"
    );
    core.module_calls.borrow_mut().clear();
    key(&mut s, &p, &core, TRK, 0);
    let fw = 1 << p.key_flags.press | 1 << p.key_flags.func;
    let verdict = s.dispatch(&core, p.key_code(PAGE), fw);
    assert_eq!(verdict, Verdict::Pass, "FUNC held: the control takes it");
    assert!(core.module_calls.borrow().is_empty());
}

#[test]
fn a_group_chord_takes_every_key_of_the_group() {
    let p = device();
    let core = core(&p);
    let mut s = Shortcuts::new();
    // a page shortcut on TRK + the third trig key
    module(
        &core,
        0,
        &[Spec(
            "local",
            Some(PAGE_ID),
            TRK,
            (TRIG1 + 2) as u16,
            PAGE_ON,
        )],
    );
    attach(&mut s, &core, 0, 1).unwrap();
    let exact = [INPUT_KEY, TRIG1, 0, INPUT_FLAG_DOWN, 0];
    write_chords(&core, &[exact]);
    FakeRoutine::answer(page_on_top(1, false, &[exact]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, TRIG1 + 2).0,
        [PAGE_ON],
        "the exact key is another key"
    );
    let group = [INPUT_KEY, TRIG1, 1, INPUT_FLAG_DOWN, 0];
    write_chords(&core, &[group]);
    FakeRoutine::answer(page_on_top(1, false, &[group]));
    assert!(
        press(&mut s, &p, &core, TRK, TRIG1 + 2).0.is_empty(),
        "the group holds it"
    );
    // a group of the page keys does not hold a trig key
    let pages = [INPUT_KEY, PAGE, 1, INPUT_FLAG_DOWN, 0];
    write_chords(&core, &[pages]);
    FakeRoutine::answer(page_on_top(1, false, &[pages]));
    assert_eq!(press(&mut s, &p, &core, TRK, TRIG1 + 2).0, [PAGE_ON]);
}

#[test]
fn core_ui_is_asked_once_when_a_chord_starts_and_never_for_a_key_no_binding_waits_for() {
    let (p, core, mut s) = both();
    FakeRoutine::answer(page_on_top(2, false, &[]));
    key(&mut s, &p, &core, YES, 0);
    key(&mut s, &p, &core, YES, KeyFlags::RELEASE);
    assert_eq!(FakeRoutine::asked(), 0, "no binding waits for YES");
    key(&mut s, &p, &core, TRK, 0);
    assert_eq!(
        FakeRoutine::asked(),
        1,
        "TRK holds a binding: the chord starts"
    );
    key(&mut s, &p, &core, PAGE, 0);
    key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
    key(&mut s, &p, &core, PAGE, 0);
    assert_eq!(FakeRoutine::asked(), 1, "the chord keeps its answer");
    key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
    assert_eq!(FakeRoutine::asked(), 1, "a release asks nothing");
    key(&mut s, &p, &core, TRK, KeyFlags::RELEASE);
    key(&mut s, &p, &core, TRK, 0);
    assert_eq!(
        FakeRoutine::asked(),
        2,
        "all keys were up: a new chord asks again"
    );
}

#[test]
fn a_page_shortcut_still_fires_when_the_hold_key_covered_the_page() {
    // on the device the held key (TRK, FUNC) passes to the firmware, which pushes a stock view over the page
    let (p, core, mut s) = both();
    core.module_calls.borrow_mut().clear();
    FakeRoutine::answer(page_on_top(2, false, &[]));
    key(&mut s, &p, &core, TRK, 0);
    FakeRoutine::answer(None);
    let verdict = key(&mut s, &p, &core, PAGE, 0);
    key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
    key(&mut s, &p, &core, TRK, KeyFlags::RELEASE);
    assert_eq!(verdict, Verdict::Swallow);
    let ran: Vec<u32> = core
        .module_calls
        .borrow()
        .iter()
        .map(|c| c.1 as u32)
        .filter(|a| a % 0x100 == 0)
        .collect();
    assert_eq!(ran, [PAGE_ON], "the page was on top when TRK went down");
    assert_eq!(
        FakeRoutine::asked(),
        0,
        "the answer of the chord start was kept"
    );
}

#[test]
fn a_page_that_opens_while_the_hold_key_is_held_does_not_take_the_chord() {
    let (p, core, mut s) = both();
    core.module_calls.borrow_mut().clear();
    FakeRoutine::answer(None);
    key(&mut s, &p, &core, TRK, 0);
    FakeRoutine::answer(page_on_top(2, false, &[]));
    key(&mut s, &p, &core, PAGE, 0);
    key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
    key(&mut s, &p, &core, TRK, KeyFlags::RELEASE);
    let ran: Vec<u32> = core
        .module_calls
        .borrow()
        .iter()
        .map(|c| c.1 as u32)
        .filter(|a| a % 0x100 == 0)
        .collect();
    assert_eq!(
        ran,
        [GLOBAL_ON],
        "the chord started on no page: the global shortcut"
    );
}

#[test]
fn bindings_clash_only_within_one_scope() {
    let p = device();
    let core = core(&p);
    let mut s = Shortcuts::new();
    // module 1: a global binding and two of one page on one pair of keys; module 2: a page with the same id on the same keys too
    module(
        &core,
        0,
        &[
            Spec("global", None, TRK, PAGE as u16, GLOBAL_ON),
            Spec("local", Some(PAGE_ID), TRK, PAGE as u16, PAGE_ON),
            Spec("again", Some(PAGE_ID), TRK, PAGE as u16, PAGE_ON + 0x100),
        ],
    );
    module(
        &core,
        1,
        &[Spec(
            "theirs",
            Some(PAGE_ID),
            TRK,
            PAGE as u16,
            PAGE_ON + 0x200,
        )],
    );
    attach(&mut s, &core, 0, 1).unwrap();
    attach(&mut s, &core, 1, 2).unwrap();
    let clashed: Vec<bool> = (0..4)
        .map(|i| s.bindings().get(i).unwrap().clashed)
        .collect();
    assert_eq!(
        clashed,
        [false, false, true, false],
        "the page's second binding clashes with its first; the global one, and the page of another module, do not"
    );
    let clashes = core
        .calls()
        .iter()
        .filter(|c| matches!(c, ServiceCall::Log { kind, .. } if *kind == logk::SHORTCUT_CLASH))
        .count();
    assert_eq!(clashes, 1);
    // the first owner of a clash in a scope is back when its keeper goes
    detach(&mut s, &core, 2);
    assert!(
        s.bindings().get(2).unwrap().clashed,
        "its keeper is still there"
    );
}

#[test]
fn core_uis_words_name_a_module_page_and_nothing_else() {
    let words = |owner: u32| [owner, id(PAGE_ID), CHORDS, 2, 1];
    let page = TopPage::from_words(words(3)).unwrap();
    assert_eq!(
        (page.owner(), page.scope(), page.chords(), page.modal()),
        (3, id(PAGE_ID), (CHORDS, 2), true)
    );
    assert_eq!(TopPage::from_words(words(0)), None, "no owner");
    // the address of core/ui's token (a core module's view) has a low byte that is a valid id: it is not cut
    assert_eq!(TopPage::from_words(words(0x4012_3403)), None);
}
