extern crate std;

use crate::{Browser, BrowserAction, Category, Fit, InfoFacts, Listing, ModuleEntry};
use core::mem::MaybeUninit;
use dkcontrols::{Chord, ChordSink, Control, ControlEvent, EventFlags, PanelSide};
use dkheader::category;
use std::string::String;
use std::vec::Vec;

fn entry(name: &'static str) -> ModuleEntry<'static> {
    ModuleEntry::new(name, name, Category::of(category::FX).unwrap())
}

fn browser(names: &[&'static str]) -> Browser {
    let mut slot = MaybeUninit::<Browser>::uninit();
    // SAFETY: init writes the whole slot.
    let mut b = unsafe {
        Browser::init(slot.as_mut_ptr());
        slot.assume_init()
    };
    let entries: Vec<_> = names.iter().map(|n| entry(n)).collect();
    b.rebuild(&entries);
    b
}

/// Records every push of chords, as the view pool would keep them.
#[derive(Default)]
struct Pool {
    pushes: Vec<(&'static [Chord], bool)>,
}

impl ChordSink for Pool {
    fn set_chords(&mut self, chords: &'static [Chord], modal: bool) {
        self.pushes.push((chords, modal));
    }
}

fn input(b: &mut Browser, event: &ControlEvent) -> BrowserAction {
    b.input(0, event, &mut Pool::default())
}

fn press(c: Control) -> ControlEvent {
    ControlEvent::key(c, EventFlags::from_bits(EventFlags::DOWN))
}

fn release(c: Control) -> ControlEvent {
    ControlEvent::key(c, EventFlags::from_bits(EventFlags::TAP))
}

fn turn(counts: i32) -> ControlEvent {
    ControlEvent::turn(Control::Level, counts, false, false)
}

#[test]
fn up_and_down_move_the_cursor_and_stop_at_the_ends() {
    let mut b = browser(&["a", "b", "c"]);
    assert_eq!(input(&mut b, &press(Control::Up)), BrowserAction::Consumed);
    assert_eq!(b.cursor(), 0);
    assert_eq!(input(&mut b, &press(Control::Down)), BrowserAction::Moved);
    assert_eq!(input(&mut b, &press(Control::Down)), BrowserAction::Moved);
    assert_eq!(
        input(&mut b, &press(Control::Down)),
        BrowserAction::Consumed
    );
    assert_eq!(b.cursor(), 2);
}

#[test]
fn a_repeat_of_a_held_key_moves_again() {
    let mut b = browser(&["a", "b", "c", "d"]);
    let repeat = ControlEvent::key(
        Control::Down,
        EventFlags::from_bits(EventFlags::DOWN | EventFlags::REPEAT),
    );
    input(&mut b, &press(Control::Down));
    assert_eq!(input(&mut b, &repeat), BrowserAction::Moved);
    assert_eq!(b.cursor(), 2);
    // the release of the press is the list's too, and moves nothing
    assert_eq!(
        input(&mut b, &release(Control::Down)),
        BrowserAction::Consumed
    );
    assert_eq!(b.cursor(), 2);
}

#[test]
fn yes_picks_the_row_on_its_release_and_no_goes_back() {
    let mut b = browser(&["a", "b"]);
    input(&mut b, &press(Control::Down));
    assert_eq!(input(&mut b, &press(Control::Yes)), BrowserAction::Consumed);
    assert_eq!(
        input(&mut b, &release(Control::Yes)),
        BrowserAction::Picked(1)
    );
    assert_eq!(tap(&mut b, Control::No), BrowserAction::Back);
}

#[test]
fn an_empty_list_picks_nothing() {
    let mut b = browser(&[]);
    assert_eq!(
        input(&mut b, &press(Control::Yes)),
        BrowserAction::Unhandled
    );
    assert_eq!(
        input(&mut b, &release(Control::Yes)),
        BrowserAction::Unhandled
    );
}

#[test]
fn a_key_the_list_does_not_use_is_unhandled() {
    let mut b = browser(&["a"]);
    assert_eq!(
        input(&mut b, &press(Control::Trig(3))),
        BrowserAction::Unhandled
    );
    assert_eq!(
        input(&mut b, &press(Control::Other)),
        BrowserAction::Unhandled
    );
}

#[test]
fn the_level_encoder_turns_with_the_stock_feel() {
    // a knob at rest swallows its first counts (the dead zone), then a row is 6 counts
    let mut b = browser(&["a", "b", "c", "d", "e"]);
    assert_eq!(input(&mut b, &turn(6)), BrowserAction::Consumed);
    assert_eq!(input(&mut b, &turn(6)), BrowserAction::Consumed);
    assert_eq!(b.cursor(), 0);
    assert_eq!(input(&mut b, &turn(6)), BrowserAction::Moved);
    assert_eq!(b.cursor(), 1);
}

#[test]
fn the_cursor_follows_its_module_when_the_entries_change() {
    let mut b = browser(&["b", "c", "d"]);
    input(&mut b, &press(Control::Down)); // on c
    b.rebuild(&[entry("a"), entry("b"), entry("c"), entry("d")]);
    assert_eq!(b.cursor(), 2);
    assert_eq!(b.entry_index(b.cursor()), Some(2));
}

#[test]
fn the_cursor_is_clamped_when_its_module_leaves() {
    let mut b = browser(&["a", "b", "c"]);
    input(&mut b, &press(Control::Down));
    input(&mut b, &press(Control::Down));
    b.rebuild(&[entry("a")]);
    assert_eq!(b.cursor(), 0);
}

#[test]
fn an_empty_browser_keeps_the_cursor_at_zero() {
    let mut b = browser(&[]);
    input(&mut b, &press(Control::Down));
    assert_eq!((b.cursor(), b.count(), b.entry_index(0)), (0, 0, None));
}

fn mixed() -> Browser {
    let mut slot = MaybeUninit::<Browser>::uninit();
    // SAFETY: init writes the whole slot.
    let mut b = unsafe {
        Browser::init(slot.as_mut_ptr());
        slot.assume_init()
    };
    let kinds = [
        category::MACHINES,
        category::FX,
        category::TOOLS,
        category::FX,
    ];
    let names = ["wave", "echo", "seq", "reverb"];
    let entries: Vec<_> = names
        .iter()
        .zip(kinds)
        .map(|(n, k)| ModuleEntry::new(n, n, Category::of(k).unwrap()))
        .collect();
    b.rebuild(&entries);
    b
}

fn tap(b: &mut Browser, c: Control) -> BrowserAction {
    input(b, &press(c));
    input(b, &release(c))
}

fn panel_texts(b: &Browser) -> Vec<String> {
    (0..b.panel_count())
        .map(|i| {
            let mut out = [0u8; 32];
            let n = b.panel_item(i, &mut out);
            String::from_utf8(out[..n].to_vec()).unwrap()
        })
        .collect()
}

fn on_row(b: &Browser) -> usize {
    b.entry_index(b.cursor()).unwrap()
}

#[test]
fn left_opens_the_panel_and_right_or_no_closes_it_without_closing_the_view() {
    let mut b = mixed();
    assert!(!b.panel_open());
    assert_eq!(
        input(&mut b, &press(Control::Left)),
        BrowserAction::Consumed
    );
    assert!(b.panel_open());
    assert_eq!(panel_texts(&b), ["SORT NAME", "FILTER"]);
    assert!(!b.panel_checks());
    assert_eq!(
        input(&mut b, &press(Control::Right)),
        BrowserAction::Consumed
    );
    assert!(!b.panel_open());
    input(&mut b, &press(Control::Left));
    assert_eq!(tap(&mut b, Control::No), BrowserAction::Consumed);
    assert!(!b.panel_open());
    assert_eq!(
        tap(&mut b, Control::No),
        BrowserAction::Back,
        "NO at the list closes the view"
    );
}

#[test]
fn a_key_the_panel_does_not_use_goes_on_and_the_list_does_not_move_under_it() {
    let mut b = mixed();
    input(&mut b, &press(Control::Left));
    assert_eq!(
        input(&mut b, &press(Control::Trig(3))),
        BrowserAction::Unhandled
    );
    let at = b.cursor();
    input(&mut b, &press(Control::Down));
    assert_eq!(b.cursor(), at, "DOWN moves the panel's rows");
    assert_eq!(b.panel_selected(), 1);
}

#[test]
fn sort_is_chosen_from_its_page_and_the_cursor_stays_on_its_module() {
    let mut b = mixed();
    assert_eq!(on_row(&b), 1, "echo is first by name");
    input(&mut b, &press(Control::Left));
    assert_eq!(
        tap(&mut b, Control::Yes),
        BrowserAction::Consumed,
        "SORT opens its page"
    );
    assert_eq!(panel_texts(&b), ["NAME", "KIND", "LOADED"]);
    assert!(b.panel_checks() && b.panel_checked(0) && !b.panel_checked(1));
    assert_eq!(b.panel_selected(), 0, "on the key in force");
    input(&mut b, &press(Control::Down));
    assert_eq!(tap(&mut b, Control::Yes), BrowserAction::Changed);
    // by kind: machines, then fx, then tools; the cursor followed echo to its new row
    assert_eq!(
        (0..4)
            .map(|r| b.entry_index(r).unwrap())
            .collect::<Vec<_>>(),
        [0, 1, 3, 2]
    );
    assert_eq!(on_row(&b), 1);
    assert_eq!(
        panel_texts(&b),
        ["SORT KIND", "FILTER"],
        "back on the first page"
    );
    // the page opens on the key in force
    tap(&mut b, Control::Yes);
    assert_eq!(b.panel_selected(), 1);
}

#[test]
fn filter_ticks_kinds_one_by_one_and_clear_empties_it() {
    let mut b = mixed();
    input(&mut b, &press(Control::Left));
    input(&mut b, &press(Control::Down));
    tap(&mut b, Control::Yes); // FILTER page
    let words = panel_texts(&b);
    assert_eq!(words[0], "<CLEAR>");
    assert_eq!(words.len(), 1 + 7);
    let fx = words.iter().position(|w| w == "FX").unwrap() as u32;
    for _ in 0..fx {
        input(&mut b, &press(Control::Down));
    }
    assert_eq!(tap(&mut b, Control::Yes), BrowserAction::Changed);
    assert_eq!(b.count(), 2);
    assert!(b.panel_checked(fx as usize) && !b.panel_checked(0));
    assert_eq!(
        tap(&mut b, Control::Yes),
        BrowserAction::Changed,
        "the same row unticks it"
    );
    assert_eq!(b.count(), 4);
    tap(&mut b, Control::Yes);
    let mut out = [0u8; 32];
    assert!(b.bar_text(&mut out) > 0);
    for _ in 0..fx {
        input(&mut b, &press(Control::Up));
    }
    assert_eq!(tap(&mut b, Control::Yes), BrowserAction::Changed, "<CLEAR>");
    assert_eq!((b.count(), b.bar_text(&mut out)), (4, 0));
}

#[test]
fn no_goes_back_one_page_then_leaves_the_panel() {
    let mut b = mixed();
    input(&mut b, &press(Control::Left));
    tap(&mut b, Control::Yes); // SORT page
    assert_eq!(tap(&mut b, Control::No), BrowserAction::Consumed);
    assert!(b.panel_open());
    assert_eq!(panel_texts(&b)[1], "FILTER");
    assert_eq!(tap(&mut b, Control::No), BrowserAction::Consumed);
    assert!(!b.panel_open());
}

#[test]
fn a_filter_that_leaves_nothing_says_so_and_a_hidden_change_still_counts() {
    let mut b = mixed();
    assert!(!b.is_empty_result());
    input(&mut b, &press(Control::Left));
    input(&mut b, &press(Control::Down));
    tap(&mut b, Control::Yes);
    // the last kind of the declaration has no module on this card
    let last = b.panel_count() as u32 - 1;
    for _ in 0..last {
        input(&mut b, &press(Control::Down));
    }
    tap(&mut b, Control::Yes);
    assert_eq!(b.count(), 0);
    assert!(b.is_empty_result());
    // the keys of the list do nothing on no rows, and the panel still answers
    tap(&mut b, Control::No);
    tap(&mut b, Control::No);
    assert_eq!(tap(&mut b, Control::Yes), BrowserAction::Unhandled);
}

#[test]
fn an_unused_key_is_unhandled_and_the_level_push_and_encoder_clicks_are_consumed() {
    let mut b = mixed();
    assert_eq!(
        input(&mut b, &press(Control::Other)),
        BrowserAction::Unhandled
    );
    assert_eq!(
        input(&mut b, &press(Control::Trig(0))),
        BrowserAction::Unhandled
    );
    assert_eq!(
        input(&mut b, &press(Control::LevelPush)),
        BrowserAction::Consumed
    );
    assert_eq!(
        input(&mut b, &press(Control::EncoderClick(2))),
        BrowserAction::Consumed
    );
}

fn facts() -> InfoFacts<'static> {
    InfoFacts {
        author: "dk",
        version: Some(1 << 16),
        size: "212K",
        dsp: "DSP 1%",
        cpu: "CPU 1%",
        needs: "DK-OSC",
        fit: Fit::Fits,
        result: "",
        traced: false,
    }
}

#[test]
fn right_opens_the_actions_of_the_module_and_left_or_no_closes_them() {
    let mut b = mixed();
    assert_eq!(
        input(&mut b, &press(Control::Right)),
        BrowserAction::Consumed
    );
    assert_eq!(b.panel_side(), Some(PanelSide::Right));
    assert_eq!(panel_texts(&b), ["LOAD", "INFO"]);
    assert!(!b.panel_checks());
    assert_eq!(
        input(&mut b, &press(Control::Left)),
        BrowserAction::Consumed
    );
    assert!(!b.panel_open());
    input(&mut b, &press(Control::Right));
    assert_eq!(tap(&mut b, Control::No), BrowserAction::Consumed);
    assert!(!b.panel_open());
}

#[test]
fn the_first_action_unloads_a_ticked_module_and_is_the_same_change_as_yes() {
    let mut b = mixed();
    let mut entries: Vec<_> = ["wave", "echo", "seq", "reverb"]
        .iter()
        .map(|n| ModuleEntry::new(n, n, Category::of(category::FX).unwrap()))
        .collect();
    entries[1].loaded = true; // echo, the first row by name
    b.rebuild(&entries);
    input(&mut b, &press(Control::Right));
    assert_eq!(panel_texts(&b), ["UNLOAD", "INFO"]);
    assert_eq!(tap(&mut b, Control::Yes), BrowserAction::Picked(0));
    assert!(!b.panel_open(), "a chosen action leaves the panel");
    input(&mut b, &press(Control::Down));
    input(&mut b, &press(Control::Right));
    assert_eq!(panel_texts(&b), ["LOAD", "INFO"]);
}

#[test]
fn right_on_a_list_with_no_row_opens_nothing() {
    let mut b = browser(&[]);
    assert_eq!(
        input(&mut b, &press(Control::Right)),
        BrowserAction::Consumed
    );
    assert!(!b.panel_open());
}

#[test]
fn info_asks_for_the_module_under_the_cursor_and_the_page_takes_the_keys_until_no() {
    let mut b = mixed();
    input(&mut b, &press(Control::Down));
    input(&mut b, &release(Control::Down));
    input(&mut b, &press(Control::Right));
    input(&mut b, &press(Control::Down));
    input(&mut b, &release(Control::Down));
    assert_eq!(tap(&mut b, Control::Yes), BrowserAction::InfoWanted(1));
    assert!(!b.info_open(), "the page opens when the view has the facts");
    let e = *b.entry(1).unwrap();
    b.open_info(&e, &facts(), &mut Pool::default());
    assert!(b.info_open());
    assert_eq!(b.info_count(), 9);
    let (mut l, mut v) = ([0u8; 16], [0u8; 48]);
    assert_eq!(
        b.info_row(0, &mut l, &mut v),
        Some((4, e.category.word().len()))
    );
    assert_eq!(b.info_row(9, &mut l, &mut v), None);
    // DOWN scrolls the page and the list under it stays where it is
    let at = b.cursor();
    input(&mut b, &press(Control::Down));
    input(&mut b, &release(Control::Down));
    assert_eq!(b.info_top(), 1, "the first DOWN moves the page");
    assert_eq!(b.cursor(), at);
    assert_eq!(
        input(&mut b, &press(Control::Trig(0))),
        BrowserAction::Unhandled
    );
    assert_eq!(tap(&mut b, Control::No), BrowserAction::Consumed);
    assert!(!b.info_open());
    assert_eq!(
        tap(&mut b, Control::No),
        BrowserAction::Back,
        "NO again closes the view"
    );
}

#[test]
fn opening_info_twice_replaces_the_page_at_its_top() {
    let mut b = mixed();
    let e = *b.entry(0).unwrap();
    b.open_info(&e, &facts(), &mut Pool::default());
    input(&mut b, &press(Control::Down));
    b.open_info(&e, &facts(), &mut Pool::default());
    assert_eq!(b.info_top(), 0);
    assert_eq!(b.info_count(), 9);
}

fn input_to(b: &mut Browser, pool: &mut Pool, event: &ControlEvent) -> BrowserAction {
    b.input(0, event, pool)
}

#[test]
fn a_move_of_the_focus_pushes_the_chords_of_the_screen_that_has_it() {
    use dkcontrols::{ListCursor, ScrollView, SidePanel};
    let mut b = mixed();
    let mut pool = Pool::default();
    b.connect(core::ptr::NonNull::<u8>::dangling().as_ptr(), &mut pool);
    assert_eq!(pool.pushes.last(), Some(&(ListCursor::CHORDS, false)));
    input_to(&mut b, &mut pool, &press(Control::Left));
    assert_eq!(pool.pushes.last(), Some(&(SidePanel::CHORDS, false)));
    input_to(&mut b, &mut pool, &press(Control::Right));
    assert_eq!(pool.pushes.last(), Some(&(ListCursor::CHORDS, false)));
    let e = *b.entry(0).unwrap();
    b.open_info(&e, &facts(), &mut pool);
    assert_eq!(pool.pushes.last(), Some(&(ScrollView::CHORDS, false)));
    input_to(&mut b, &mut pool, &press(Control::No));
    input_to(&mut b, &mut pool, &release(Control::No));
    assert_eq!(pool.pushes.last(), Some(&(ListCursor::CHORDS, false)));
}

#[test]
fn the_rows_the_draw_reports_are_the_page_of_a_func_move() {
    let mut b = browser(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]);
    b.set_shown(3, 8);
    let func_down = ControlEvent::key(
        Control::Down,
        EventFlags::from_bits(EventFlags::DOWN | EventFlags::FUNC),
    );
    assert_eq!(input(&mut b, &func_down), BrowserAction::Moved);
    assert_eq!(b.cursor(), 3);
}

#[test]
fn the_info_page_stops_at_the_last_screen_and_the_list_keeps_its_place() {
    let mut b = mixed();
    let e = *b.entry(0).unwrap();
    b.open_info(&e, &facts(), &mut Pool::default());
    // one line more than rows, as a wrapped value takes
    let lines = b.info_count() + 1;
    b.set_info_lines(lines, 5);
    let max = lines - 5;
    for _ in 0..20 {
        input(&mut b, &press(Control::Down));
    }
    assert_eq!(b.info_top(), max);
    for _ in 0..20 {
        input(&mut b, &press(Control::Up));
    }
    assert_eq!(b.info_top(), 0);
    assert_eq!(
        input(&mut b, &press(Control::Yes)),
        BrowserAction::Consumed,
        "the page is modal over the list"
    );
}

#[test]
fn the_bar_labels_the_filter_only_beside_a_notice() {
    use crate::panel::Choice;
    extern crate std;
    use std::string::{String, ToString};
    let mut b = mixed();
    let bar = |b: &Browser| -> String {
        let mut out = [0u8; 64];
        let n = b.bar_text(&mut out);
        core::str::from_utf8(&out[..n]).unwrap().to_string()
    };
    assert_eq!(bar(&b), "");
    b.apply(Choice::Toggle(crate::Category::of(category::FX).unwrap()));
    assert_eq!(bar(&b), "FX");
    b.set_notice("SAFE MODE: NOT LOADED");
    assert_eq!(bar(&b), "SAFE MODE: NOT LOADED  FILTER: FX");
}

#[test]
fn the_bar_says_that_not_all_modules_are_shown_beside_the_other_texts() {
    use crate::panel::Choice;
    extern crate std;
    use std::string::{String, ToString};
    let mut b = mixed();
    let bar = |b: &Browser| -> String {
        let mut out = [0u8; 128];
        let n = b.bar_text(&mut out);
        core::str::from_utf8(&out[..n]).unwrap().to_string()
    };
    b.set_listing(Listing::Unknown);
    assert_eq!(bar(&b), "MAY NOT SHOW ALL");
    b.set_listing(Listing::Cut);
    assert_eq!(bar(&b), "NOT ALL SHOWN");
    b.set_notice("SAFE MODE: NOT LOADED");
    b.apply(Choice::Toggle(crate::Category::of(category::FX).unwrap()));
    assert_eq!(bar(&b), "SAFE MODE: NOT LOADED  NOT ALL SHOWN  FILTER: FX");
    b.set_listing(Listing::Whole);
    assert_eq!(bar(&b), "SAFE MODE: NOT LOADED  FILTER: FX");
}
