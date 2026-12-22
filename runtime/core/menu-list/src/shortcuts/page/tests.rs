extern crate std;

use crate::shortcuts::fake::{chord, Call, FakeSource};
use crate::shortcuts::{ActionId, Mark, PageAction, Prompt, RowView, ShortcutsPage};
use dkcontrols::{Control, ControlEvent, EventFlags};
use dkrt_sdk::keys;

type Page = ShortcutsPage<FakeSource>;

fn key(control: Control, bits: u8) -> ControlEvent {
    ControlEvent::key(control, EventFlags::from_bits(bits))
}

/// A key pressed and released as a tap; returns the answer to the release.
fn tap(page: &mut Page, control: Control) -> PageAction {
    page.input(0, &key(control, EventFlags::DOWN));
    page.input(0, &key(control, EventFlags::TAP))
}

/// FUNC + `control` as a tap.
fn func_tap(page: &mut Page, control: Control) -> PageAction {
    page.input(0, &key(control, EventFlags::DOWN | EventFlags::FUNC));
    page.input(0, &key(control, EventFlags::TAP | EventFlags::FUNC))
}

fn tap_down(page: &mut Page) -> PageAction {
    page.input(0, &key(Control::Down, EventFlags::DOWN))
}

fn sample() -> Page {
    ShortcutsPage::new(FakeSource::sample())
}

/// The page with the cursor on the action `label`.
fn on(page: &mut Page, label: &str) {
    for row in 0..page.count() {
        if let Some(RowView::Action { row: a, .. }) = page.row(row) {
            if a.label == label {
                while page.cursor() < row {
                    tap_down(page);
                }
                return;
            }
        }
    }
    panic!("no action {label}");
}

fn keys_text(page: &Page, label: &str) -> std::string::String {
    (0..page.count())
        .find_map(|r| match page.row(r) {
            Some(RowView::Action { row, keys, .. }) if row.label == label => {
                Some(std::string::String::from(keys.as_str()))
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_list_has_a_header_for_each_module_and_the_cursor_never_rests_on_one() {
    let mut page = sample();
    assert_eq!(page.count(), 9 + 3);
    assert!(matches!(
        page.row(0),
        Some(RowView::Header {
            module: "TRACK MANAGER"
        })
    ));
    assert!(page.row(12).is_none());
    let on_action = |p: &Page| matches!(p.row(p.cursor()), Some(RowView::Action { .. }));
    assert!(on_action(&page), "starts on the first action");
    let mut seen = 1;
    while tap_down(&mut page) == PageAction::Moved {
        assert!(on_action(&page));
        seen += 1;
    }
    assert_eq!(seen, 9);
    while page.input(0, &key(Control::Up, EventFlags::DOWN)) == PageAction::Moved {
        assert!(on_action(&page));
        seen -= 1;
    }
    assert_eq!(seen, 1);
}

#[test]
fn rows_carry_keys_and_marks() {
    let page = sample();
    let marks = |label: &str| {
        (0..page.count())
            .find_map(|r| match page.row(r) {
                Some(RowView::Action { row, marks, .. }) if row.label == label => {
                    Some((row, marks))
                }
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(keys_text(&page, "SOLO TRACK"), "TRK+TRIG1-16");
    let (row, m) = marks("PREVIOUS MANTRA");
    assert!(m.has(Mark::Clash) && m.has(Mark::PageOnly));
    assert_eq!(row.clashed_by, Some("TRACK MANAGER"));
    assert!(!marks("PREVIOUS TRACK").1.has(Mark::Clash));
    assert!(marks("RANDOM MANTRA").1.has(Mark::Stock));
    assert_eq!(marks("NEXT TRACK").1.first(), None);
}

#[test]
fn yes_on_an_action_asks_the_source_to_capture() {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Changed);
    assert!(page.source().armed());
    assert_eq!(
        page.prompt(),
        Prompt::Capturing {
            label: "NEXT TRACK"
        }
    );
    // the keys of the page are the source's while it captures
    assert_eq!(
        page.input(0, &key(Control::Down, EventFlags::DOWN)),
        PageAction::Consumed
    );
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Consumed);
    assert_eq!(page.source().calls(), [Call::CaptureNext]);
}

#[test]
fn no_cancels_the_capture_and_keeps_the_keys() {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    assert_eq!(tap(&mut page, Control::No), PageAction::Changed);
    assert!(!page.source().armed());
    assert_eq!(page.prompt(), Prompt::None);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    // a chord completed after the cancel is nobody's
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::UP));
    assert!(!page.poll());
    // NO on the list closes it again
    assert_eq!(tap(&mut page, Control::No), PageAction::Close);
}

#[test]
fn a_captured_chord_becomes_the_keys_and_the_row_shows_the_change() {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    assert!(!page.poll());
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::UP));
    assert!(page.poll());
    assert_eq!(page.prompt(), Prompt::None);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+UP");
    let Some(RowView::Action { marks, .. }) = page.row(page.cursor()) else {
        panic!("the cursor stays on the action")
    };
    assert!(marks.has(Mark::Changed));
    // polling again changes nothing
    assert!(!page.poll());
}

/// The page with a stock combination captured on NEXT TRACK and the confirm pending.
fn asked() -> Page {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::FLTR));
    assert!(page.poll());
    page
}

fn confirms(page: &Page) -> usize {
    page.source()
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::ConfirmStock(_)))
        .count()
}

#[test]
fn a_stock_combination_asks_once_through_the_confirm() {
    let mut page = asked();
    assert_eq!(
        page.source().calls().last(),
        Some(&Call::ConfirmStock("OPEN THE FILTER MENU"))
    );
    assert_eq!(confirms(&page), 1);
    // the page shows the list as it was and swallows keys while the confirm is open
    assert_eq!(page.prompt(), Prompt::None);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    assert_eq!(
        page.input(0, &key(Control::Up, EventFlags::DOWN)),
        PageAction::Consumed
    );
    assert!(!page.poll());
    assert_eq!(confirms(&page), 1);
}

#[test]
fn yes_saves_the_stock_combination() {
    let mut page = asked();
    assert!(page.answer(true));
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+FLTR");
    // a repeat of the answer changes nothing
    assert!(!page.answer(true));
}

#[test]
fn no_drops_the_chord() {
    let mut page = asked();
    assert!(page.answer(false));
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    assert!(!page
        .source()
        .calls()
        .iter()
        .any(|c| matches!(c, Call::Rebind(..))));
    // a late YES (the busy confirm was already answered NO) saves nothing
    assert!(!page.answer(true));
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
}

#[test]
fn a_chord_that_is_not_stock_asks_nothing() {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::UP));
    page.poll();
    assert_eq!(confirms(&page), 0);
    assert!(!page.answer(true));
}

#[test]
fn func_no_resets_a_changed_action_to_the_default() {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::UP));
    page.poll();
    // the press is taken, and does not close the list
    assert_eq!(
        page.input(0, &key(Control::No, EventFlags::DOWN | EventFlags::FUNC)),
        PageAction::Consumed
    );
    assert_eq!(
        page.input(0, &key(Control::No, EventFlags::TAP | EventFlags::FUNC)),
        PageAction::Changed
    );
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    // again: the keys are the default already, so nothing is asked of the source
    let calls = page.source().calls().len();
    assert_eq!(func_tap(&mut page, Control::No), PageAction::Consumed);
    assert_eq!(page.source().calls().len(), calls);
}

#[test]
fn func_no_on_a_header_does_nothing() {
    let mut page = sample();
    assert_eq!(func_tap(&mut page, Control::No), PageAction::Consumed);
    assert!(page.source().calls().is_empty());
}

#[test]
fn the_cursor_stays_on_its_action_when_a_module_goes() {
    let mut page = sample();
    on(&mut page, "RETRIGGER LFO");
    let row = page.cursor();
    page.source_mut().remove_module("MANTRA");
    page.refresh();
    assert_eq!(page.cursor(), row - 4);
    let Some(RowView::Action { row, .. }) = page.row(page.cursor()) else {
        panic!("on an action")
    };
    assert_eq!(row.id, ActionId(7));
}

#[test]
fn an_empty_list_has_no_rows_and_yes_does_nothing() {
    let mut page = ShortcutsPage::new(FakeSource::empty());
    assert_eq!(page.count(), 0);
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Unhandled);
    assert!(!page.source().armed());
}
