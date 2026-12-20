//! `ChordMatcher`: the decisions of a press and a release over a table of bindings, with no core and no callbacks (a binding with no callback still carries its index).
use dkrt_svc_shortcuts::bindings::{Binding, KeyBindings};
use dkrt_svc_shortcuts::chords::{ChordMatcher, Precedence, Verdict};
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;

const TRK: u32 = 1;
const TRIG1: u32 = 3;

/// TRK held, a press of one of the three keys from TRIG1 of owner `owner`.
fn group(owner: u8) -> Binding {
    let mut b = Binding::free();
    b.owner = owner;
    b.keys = KeyPair::new(TRK as u8, KeyRange::new(TRIG1 as u8, 3));
    b
}

fn indexes(fires: &dkrt_svc_shortcuts::chords::Fires) -> Vec<u32> {
    fires.iter().map(|f| f.index).collect()
}

#[test]
fn a_press_in_a_group_reports_its_index_and_a_press_without_the_hold_key_passes() {
    let mut t = KeyBindings::new();
    t.bind(group(1));
    let mut m = ChordMatcher::new();
    assert_eq!(
        m.press(TRIG1 + 1, &t, || None, |_| Precedence::global_only())
            .0,
        Verdict::Pass,
        "no hold key"
    );
    m.release(TRIG1 + 1, &t);
    assert_eq!(
        m.press(TRK, &t, || None, |_| Precedence::global_only()).0,
        Verdict::Pass,
        "the hold key is never claimed"
    );
    let (verdict, fires) = m.press(TRIG1 + 2, &t, || None, |_| Precedence::global_only());
    assert_eq!(verdict, Verdict::Swallow);
    assert_eq!(indexes(&fires), [2]);
    assert!(m.active(&t).is_some());
}

#[test]
fn a_second_press_of_the_group_ends_the_first_press_before_it_starts() {
    let mut t = KeyBindings::new();
    t.bind(group(1));
    let mut m = ChordMatcher::new();
    m.press(TRK, &t, || None, |_| Precedence::global_only());
    m.press(TRIG1, &t, || None, |_| Precedence::global_only());
    // while the first press is still down: its `off` (index 0) comes before the `on` of the new press (index 1)
    let (verdict, fires) = m.press(TRIG1 + 1, &t, || None, |_| Precedence::global_only());
    assert_eq!(verdict, Verdict::Swallow);
    assert_eq!(indexes(&fires), [0, 1]);
}

#[test]
fn the_release_of_the_press_key_or_the_hold_key_ends_the_binding_once() {
    let mut t = KeyBindings::new();
    t.bind(group(1));
    let mut m = ChordMatcher::new();
    m.press(TRK, &t, || None, |_| Precedence::global_only());
    m.press(TRIG1 + 1, &t, || None, |_| Precedence::global_only());
    assert_eq!(m.release(TRIG1 + 1, &t).map(|f| f.index), Some(1));
    assert!(m.active(&t).is_none());
    assert!(m.release(TRK, &t).is_none(), "nothing is active any more");
    // the hold key's release ends an active binding as well
    m.press(TRK, &t, || None, |_| Precedence::global_only());
    m.press(TRIG1, &t, || None, |_| Precedence::global_only());
    assert_eq!(m.release(TRK, &t).map(|f| f.index), Some(0));
}

#[test]
fn an_active_binding_of_a_module_that_goes_ends_without_a_call() {
    let mut t = KeyBindings::new();
    t.bind(group(4));
    let mut m = ChordMatcher::new();
    m.press(TRK, &t, || None, |_| Precedence::global_only());
    m.press(TRIG1, &t, || None, |_| Precedence::global_only());
    m.end_owner(5, &t);
    assert!(
        m.active(&t).is_some(),
        "another module's binding is not ended"
    );
    m.end_owner(4, &t);
    assert!(m.active(&t).is_none());
}

#[test]
fn the_page_is_asked_when_a_chord_starts_and_kept_until_all_its_keys_are_up() {
    use core::cell::Cell;
    use dkrt_sdk::module_owner::ModuleOwner;
    use dkrt_svc_shortcuts::page::TopPage;
    let mut t = KeyBindings::new();
    t.bind(group(1));
    let asked = Cell::new(0);
    let page = || {
        asked.set(asked.get() + 1);
        Some(TopPage::new(
            ModuleOwner::from_id(1).unwrap(),
            7,
            0,
            0,
            false,
        ))
    };
    let seen = Cell::new(None);
    let rule = |p: Option<TopPage>| {
        seen.set(p);
        Precedence::global_only()
    };
    let mut m = ChordMatcher::new();
    m.press(TRIG1 + 5, &t, page, rule);
    assert_eq!(asked.get(), 0, "a key no binding waits for starts no chord");
    m.release(TRIG1 + 5, &t);
    m.press(TRK, &t, page, rule);
    m.press(TRIG1, &t, page, rule);
    m.release(TRIG1, &t);
    m.press(TRIG1 + 1, &t, page, rule);
    assert_eq!(asked.get(), 1, "asked at the hold key only");
    assert_eq!(
        seen.get().map(|p| p.owner()),
        Some(1),
        "the completing press decides over the kept page"
    );
    m.release(TRIG1 + 1, &t);
    m.release(TRK, &t);
    m.press(TRK, &t, page, rule);
    assert_eq!(asked.get(), 2, "all keys up ended the chord");
}

#[test]
fn a_hold_key_begins_a_new_chord_even_when_a_press_key_of_the_chord_before_never_came_up() {
    use core::cell::Cell;
    use dkrt_sdk::module_owner::ModuleOwner;
    use dkrt_svc_shortcuts::page::TopPage;
    let mut t = KeyBindings::new();
    t.bind(group(1));
    let asked = Cell::new(0);
    let page = || {
        asked.set(asked.get() + 1);
        Some(TopPage::new(
            ModuleOwner::from_id(1).unwrap(),
            7,
            0,
            0,
            false,
        ))
    };
    let rule = |_| Precedence::global_only();
    let mut m = ChordMatcher::new();
    m.press(TRK, &t, page, rule);
    m.press(TRIG1, &t, page, rule);
    // the firmware sends no release of the press key (a view that the press opened took it); the hold key comes up
    m.release(TRK, &t);
    m.press(TRK, &t, page, rule);
    assert_eq!(asked.get(), 2, "the second chord asks for its own page");
}

#[test]
fn a_press_key_that_is_down_again_does_not_ask_for_the_page_a_second_time() {
    use core::cell::Cell;
    use dkrt_sdk::module_owner::ModuleOwner;
    use dkrt_svc_shortcuts::page::TopPage;
    let mut t = KeyBindings::new();
    t.bind(group(1));
    let asked = Cell::new(0);
    let page = || {
        asked.set(asked.get() + 1);
        Some(TopPage::new(
            ModuleOwner::from_id(1).unwrap(),
            7,
            0,
            0,
            false,
        ))
    };
    let rule = |_| Precedence::global_only();
    let mut m = ChordMatcher::new();
    m.press(TRK, &t, page, rule);
    m.press(TRIG1, &t, page, rule);
    // its release never came: the press key goes down again while the hold key is down, as the same chord (a stock view that TRK pushed now covers the page)
    m.press(TRIG1, &t, page, rule);
    assert_eq!(asked.get(), 1, "the chord keeps the page it began over");
}
