//! Page-scoped shortcuts: what may fire at a press when a module page is on top, covered, modal, or has a focused control with chords (docs/plans/shortcuts.md 8.6a, 8.8a, 8.8c). The service reads the module's
//! tables, asks core/ui for the page on top (the fake routine answers) and decides at the press.
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::ALL;
use dkrt_abi::provider::name_hash;
use dkrt_sdk::input::{INPUT_ENCODER, INPUT_FLAG_DOWN, INPUT_FLAG_FUNC, INPUT_KEY};
use dkrt_sdk::keys::{DOWN, FUNC, NO, PAGE, TRIG1, TRK, YES};
use dkrt_sdk::logk;
use dkrt_svc_shortcuts::chords::KeyFlags;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_test_support::{FakeCore, ServiceCall};

mod support;
use dkrt_abi::binding::TargetId;
use support::session::{core, key};
use support::FakeRoutine;
use support::Owner as Shortcuts;
use support::{act, capture, owner, taken, target, Act, Modules};

/// The device of the tests: the first profile that has the keys used.
fn device() -> DeviceProfile {
    ALL.iter()
        .copied()
        .find(|p| [TRK, PAGE, YES, TRIG1].iter().all(|&k| p.key_code(k) != 0))
        .unwrap()
}

const PAGE_ID: &str = "the-page";
/// The address of the chord list of the page (inside the module's memory).
const CHORDS: u32 = 0x7000;

/// One action of a module: its name, the page it is for (`None`: global) and the keys of its binding.
struct Spec(&'static str, Option<&'static str>, u32, u32);

/// Module `owner` declares the actions of `specs`, each with a default binding.
fn module(m: &mut Modules, core: &FakeCore, owner: u8, specs: &[Spec]) {
    let acts: Vec<Act> = specs
        .iter()
        .map(|Spec(name, page, hold, press)| {
            let a = act(name, *hold, *press);
            match page {
                Some(page) => a.on_page(page),
                None => a,
            }
        })
        .collect();
    m.load(core, owner, &acts);
}

/// The actions whose `on` was fired so far, in order.
fn pressed(core: &FakeCore) -> Vec<TargetId> {
    core.fired()
        .into_iter()
        .filter(|(_, _, down)| *down)
        .map(|(t, ..)| t)
        .collect()
}

/// The page `PAGE_ID` of module `owner` is on top, with these chords of its focused control (each: kind, control, group, set, clear).
fn page_on_top(module: u8, modal: bool, chords: &[[u32; 5]]) -> Option<TopPage> {
    Some(TopPage::new(
        owner(module),
        name_hash(PAGE_ID),
        if chords.is_empty() { 0 } else { CHORDS },
        chords.len() as u32,
        modal,
    ))
}

fn write_chords(core: &FakeCore, chords: &[[u32; 5]]) {
    for (i, chord) in chords.iter().enumerate() {
        for (j, word) in chord.iter().enumerate() {
            core.mem
                .borrow_mut()
                .insert(CHORDS + 20 * i as u32 + 4 * j as u32, *word);
        }
    }
}

/// Presses `hold` then `press`, and releases both: the actions that were pressed, in order, and the verdict of the press.
fn press(
    s: &mut Shortcuts,
    p: &DeviceProfile,
    core: &FakeCore,
    hold: u32,
    press: u32,
) -> (Vec<TargetId>, Verdict) {
    let before = pressed(core).len();
    key(s, p, core, hold, 0);
    let verdict = key(s, p, core, press, 0);
    key(s, p, core, press, KeyFlags::RELEASE);
    key(s, p, core, hold, KeyFlags::RELEASE);
    (pressed(core)[before..].to_vec(), verdict)
}

fn global_on() -> TargetId {
    target(1, "global")
}

fn page_on() -> TargetId {
    target(2, "local")
}

/// Module 1 has a global action and module 2 a page action, both on TRK + PAGE.
fn both() -> (DeviceProfile, FakeCore, Shortcuts, Modules) {
    let p = device();
    let core = core(&p);
    let mut m = Modules::default();
    module(&mut m, &core, 1, &[Spec("global", None, TRK, PAGE)]);
    module(&mut m, &core, 2, &[Spec("local", Some(PAGE_ID), TRK, PAGE)]);
    let mut s = Shortcuts::new();
    s.refresh(&core);
    (p, core, s, m)
}

#[test]
fn a_page_shortcut_fires_only_while_its_page_is_on_top() {
    let (p, core, mut s, _m) = both();
    FakeRoutine::answer(page_on_top(2, false, &[]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE),
        (vec![page_on()], Verdict::Swallow)
    );
    // no module page is on top (closed, covered by a stock view, still opening)
    FakeRoutine::answer(None);
    let (ran, _) = press(&mut s, &p, &core, TRK, PAGE);
    assert_eq!(
        ran,
        [global_on()],
        "only the global shortcut of the same keys"
    );
    // another module's page with the same id is not its page
    FakeRoutine::answer(page_on_top(1, false, &[]));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [global_on()]);
    // another page of the same module
    FakeRoutine::answer(Some(TopPage::new(
        owner(2),
        name_hash("another-page"),
        0,
        0,
        false,
    )));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [global_on()]);
}

#[test]
fn a_page_shortcut_wins_the_keys_of_a_global_one_while_its_page_is_on_top() {
    let (p, core, mut s, _m) = both();
    FakeRoutine::answer(page_on_top(2, false, &[]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE).0,
        [page_on()],
        "not the global one"
    );
    FakeRoutine::answer(None);
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE).0,
        [global_on()],
        "the global one is back"
    );
}

#[test]
fn a_page_that_is_modal_lets_no_shortcut_fire() {
    let (p, core, mut s, _m) = both();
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
fn a_question_of_the_firmware_keeps_yes_and_no_from_every_shortcut() {
    let device = device();
    for held in [YES, NO] {
        let core = support::session::core(&device);
        let mut modules = Modules::default();
        let acts = [
            act("answer", held, TRIG1),
            act("answered", TRK, held),
            act("other", TRK, TRIG1),
        ];
        modules.load(&core, 1, &acts);
        let mut s = Shortcuts::new();
        s.refresh(&core);
        FakeRoutine::answer(Some(TopPage::QUESTION));
        // the question closes at the press of the hold key: the chord keeps what was on top then
        key(&mut s, &device, &core, held, 0);
        FakeRoutine::answer(None);
        assert_eq!(key(&mut s, &device, &core, TRIG1, 0), Verdict::Pass);
        assert!(core.fired().is_empty());
        key(&mut s, &device, &core, TRIG1, KeyFlags::RELEASE);
        key(&mut s, &device, &core, held, KeyFlags::RELEASE);

        FakeRoutine::answer(Some(TopPage::QUESTION));
        key(&mut s, &device, &core, TRK, 0);
        assert_eq!(key(&mut s, &device, &core, held, 0), Verdict::Pass);
        assert_eq!(key(&mut s, &device, &core, TRIG1, 0), Verdict::Swallow);
        assert_eq!(pressed(&core), [target(1, "other")]);
    }
}

#[test]
fn a_chord_of_the_focused_control_wins_over_every_shortcut() {
    let (p, core, mut s, _m) = both();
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
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [page_on()]);
    // so does a chord of the turn of an encoder with the number of the key
    let turn = [INPUT_ENCODER, PAGE, 0, 0, 0];
    write_chords(&core, &[turn]);
    FakeRoutine::answer(page_on_top(2, false, &[turn]));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [page_on()]);
}

#[test]
fn a_capture_takes_the_chord_before_the_focused_control_s_chords() {
    let p = device();
    let core = core(&p);
    let mut s = Shortcuts::new();
    let mut m = Modules::default();
    module(&mut m, &core, 1, &[Spec("global", None, FUNC, DOWN)]);
    module(&mut m, &core, 2, &[Spec("local", Some(PAGE_ID), TRK, PAGE)]);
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
    assert!(core.fired().is_empty());

    // capture armed: the press is swallowed, so the list never sees it, and the page reads the chord
    assert_eq!(capture(&mut s, &core, 2, "local"), Ok(()));
    assert_eq!(key(&mut s, &p, &core, FUNC, 0), Verdict::Swallow);
    assert_eq!(
        s.dispatch(&core, p.key_code(DOWN), func_down),
        Verdict::Swallow
    );
    let taken = taken(&s, &core);
    assert_eq!(
        (taken.phase, taken.hold, taken.press_first),
        (2, FUNC as u16, DOWN as u16)
    );
    assert!(core.fired().is_empty());
}

#[test]
fn a_chord_names_the_flags_of_the_event_it_takes() {
    let (p, core, mut s, _m) = both();
    // a chord of the release of the key (down clear) is not a press
    let release = [INPUT_KEY, PAGE, 0, 0, INPUT_FLAG_DOWN];
    write_chords(&core, &[release]);
    FakeRoutine::answer(page_on_top(2, false, &[release]));
    assert_eq!(press(&mut s, &p, &core, TRK, PAGE).0, [page_on()]);
    // a chord that needs FUNC held takes the press with FUNC and not without
    let with_func = [INPUT_KEY, PAGE, 0, INPUT_FLAG_DOWN | INPUT_FLAG_FUNC, 0];
    write_chords(&core, &[with_func]);
    FakeRoutine::answer(page_on_top(2, false, &[with_func]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, PAGE).0,
        [page_on()],
        "FUNC is not held"
    );
    let before = pressed(&core).len();
    key(&mut s, &p, &core, TRK, 0);
    let fw = 1 << p.key_flags.press | 1 << p.key_flags.func;
    let verdict = s.dispatch(&core, p.key_code(PAGE), fw);
    assert_eq!(verdict, Verdict::Pass, "FUNC held: the control takes it");
    assert_eq!(pressed(&core).len(), before);
}

#[test]
fn a_group_chord_takes_every_key_of_the_group() {
    let p = device();
    let core = core(&p);
    let mut s = Shortcuts::new();
    // a page shortcut on TRK + the third trig key
    let mut m = Modules::default();
    module(
        &mut m,
        &core,
        1,
        &[Spec("local", Some(PAGE_ID), TRK, TRIG1 + 2)],
    );
    let exact = [INPUT_KEY, TRIG1, 0, INPUT_FLAG_DOWN, 0];
    write_chords(&core, &[exact]);
    FakeRoutine::answer(page_on_top(1, false, &[exact]));
    assert_eq!(
        press(&mut s, &p, &core, TRK, TRIG1 + 2).0,
        [target(1, "local")],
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
    assert_eq!(
        press(&mut s, &p, &core, TRK, TRIG1 + 2).0,
        [target(1, "local")]
    );
}

#[test]
fn core_ui_is_asked_once_when_a_chord_starts_and_never_for_a_key_no_binding_waits_for() {
    let (p, core, mut s, _m) = both();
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
    let (p, core, mut s, _m) = both();
    FakeRoutine::answer(page_on_top(2, false, &[]));
    key(&mut s, &p, &core, TRK, 0);
    FakeRoutine::answer(None);
    let verdict = key(&mut s, &p, &core, PAGE, 0);
    key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
    key(&mut s, &p, &core, TRK, KeyFlags::RELEASE);
    assert_eq!(verdict, Verdict::Swallow);
    let ran = pressed(&core);
    assert_eq!(ran, [page_on()], "the page was on top when TRK went down");
    assert_eq!(
        FakeRoutine::asked(),
        0,
        "the answer of the chord start was kept"
    );
}

#[test]
fn a_page_that_opens_while_the_hold_key_is_held_does_not_take_the_chord() {
    let (p, core, mut s, _m) = both();
    FakeRoutine::answer(None);
    key(&mut s, &p, &core, TRK, 0);
    FakeRoutine::answer(page_on_top(2, false, &[]));
    key(&mut s, &p, &core, PAGE, 0);
    key(&mut s, &p, &core, PAGE, KeyFlags::RELEASE);
    key(&mut s, &p, &core, TRK, KeyFlags::RELEASE);
    let ran = pressed(&core);
    assert_eq!(
        ran,
        [global_on()],
        "the chord started on no page: the global shortcut"
    );
}

#[test]
fn bindings_clash_only_within_one_scope() {
    let p = device();
    let core = core(&p);
    let mut s = Shortcuts::new();
    let mut m = Modules::default();
    // module 1: a global binding and two of one page on one pair of keys; module 2: a page with the same id on the same keys too
    module(
        &mut m,
        &core,
        1,
        &[
            Spec("global", None, TRK, PAGE),
            Spec("local", Some(PAGE_ID), TRK, PAGE),
            Spec("again", Some(PAGE_ID), TRK, PAGE),
        ],
    );
    module(
        &mut m,
        &core,
        2,
        &[Spec("theirs", Some(PAGE_ID), TRK, PAGE)],
    );
    s.refresh(&core);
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
    m.unload(&core, 2);
    s.refresh(&core);
    assert!(
        s.bindings().get(2).unwrap().clashed,
        "its keeper is still there"
    );
}

#[test]
fn core_uis_words_name_a_module_page_and_nothing_else() {
    let words = |owner: u32| [owner, name_hash(PAGE_ID), CHORDS, 2, 1];
    let page = TopPage::from_words(words(3)).unwrap();
    assert_eq!(
        (page.owner(), page.scope(), page.chords(), page.modal()),
        (3, name_hash(PAGE_ID), (CHORDS, 2), true)
    );
    assert_eq!(TopPage::from_words(words(0)), None, "no owner");
    // the address of core/ui's token (a core module's view) has a low byte that is a valid id: it is not cut
    assert_eq!(TopPage::from_words(words(0x4012_3403)), None);
}
