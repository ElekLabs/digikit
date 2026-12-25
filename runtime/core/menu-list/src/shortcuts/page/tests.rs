extern crate std;

use std::vec::Vec;

use crate::shortcuts::fake::{chord, Call, FakeSource};
use crate::shortcuts::{
    ActionId, ActionRow, Level, Mark, Marks, Note, PageAction, RowView, SaveRefusal, Scope,
    ShortcutsPage,
};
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

/// The page with the cursor on the module `name` of the first level and that module open.
fn open(page: &mut Page, name: &str) {
    assert_eq!(page.level(), Level::Modules);
    for row in 0..page.count() {
        if let Some(RowView::Module { name: n, .. }) = page.row(row) {
            if n == name {
                while page.cursor() < row {
                    tap_down(page);
                }
                assert_eq!(tap(page, Control::Yes), PageAction::Changed);
                assert_eq!(page.level(), Level::Actions);
                return;
            }
        }
    }
    panic!("no module {name}");
}

/// The page with the module of action `label` open and the cursor on it.
fn on(page: &mut Page, label: &str) {
    let module = match label {
        "NEXT TRACK" | "PREVIOUS TRACK" | "SOLO TRACK" => "TRACK MANAGER",
        "NEXT MANTRA" | "PREVIOUS MANTRA" | "RANDOM MANTRA" => "MANTRA",
        _ => "LFO",
    };
    if page.level() == Level::Modules {
        open(page, module);
    }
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

fn module(p: &Page, r: usize) -> (&str, usize, bool) {
    match p.row(r) {
        Some(RowView::Module {
            name,
            actions,
            clash,
        }) => (name, actions, clash),
        other => panic!("not a module row: {other:?}"),
    }
}

#[test]
fn the_first_level_lists_the_modules_with_their_action_counts_and_clashes() {
    let mut page = sample();
    assert_eq!(page.level(), Level::Modules);
    assert_eq!(page.count(), 3);
    assert!(page.row(3).is_none());

    assert_eq!(module(&page, 0), ("TRACK MANAGER", 3, false));
    assert_eq!(module(&page, 1), ("MANTRA", 4, true));
    assert_eq!(module(&page, 2), ("LFO", 4, true));
    // the cursor walks the three rows and stops at the ends
    assert_eq!(page.cursor(), 0);
    assert_eq!(tap_down(&mut page), PageAction::Moved);
    assert_eq!(tap_down(&mut page), PageAction::Moved);
    assert_eq!(tap_down(&mut page), PageAction::Consumed);
    assert_eq!(page.cursor(), 2);
    assert_eq!(
        page.input(0, &key(Control::Up, EventFlags::DOWN)),
        PageAction::Moved
    );
    assert_eq!(page.cursor(), 1);
}

#[test]
fn no_on_the_modules_closes_the_page() {
    let mut page = sample();
    assert_eq!(tap(&mut page, Control::No), PageAction::Close);
}

#[test]
fn yes_or_right_opens_the_module_under_the_cursor_on_its_first_action() {
    let mut page = sample();
    tap_down(&mut page);
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Changed);
    assert_eq!(page.level(), Level::Actions);
    assert_eq!(page.open_module_name(), Some("MANTRA"));
    assert_eq!(page.count(), 4);
    assert_eq!(page.cursor(), 0);
    let Some(RowView::Action { row, .. }) = page.row(0) else {
        panic!("an action")
    };
    assert_eq!(row.label, "NEXT MANTRA");
    assert!(page.row(4).is_none());
    // RIGHT does the same from the first level
    let mut page = sample();
    assert_eq!(
        page.input(0, &key(Control::Right, EventFlags::DOWN)),
        PageAction::Changed
    );
    assert_eq!(page.open_module_name(), Some("TRACK MANAGER"));
    // FUNC + RIGHT is the list's bigger step: it does not open
    let mut page = sample();
    func_tap(&mut page, Control::Right);
    assert_eq!(page.level(), Level::Modules);
}

#[test]
fn no_on_the_actions_goes_back_to_the_modules_on_the_module_that_was_open() {
    let mut page = sample();
    open(&mut page, "LFO");
    tap_down(&mut page);
    assert_eq!(page.cursor(), 1);
    assert_eq!(tap(&mut page, Control::No), PageAction::Changed);
    assert_eq!(page.level(), Level::Modules);
    assert_eq!(page.cursor(), 2);
    assert_eq!(page.open_module_name(), None);
    // the module opens again on its first action
    tap(&mut page, Control::Yes);
    assert_eq!(page.cursor(), 0);
}

#[test]
fn the_actions_scroll_in_a_window_and_stop_at_the_ends() {
    let mut page = sample();
    open(&mut page, "TRACK MANAGER");
    assert_eq!(tap_down(&mut page), PageAction::Moved);
    assert_eq!(tap_down(&mut page), PageAction::Moved);
    assert_eq!(tap_down(&mut page), PageAction::Consumed);
    assert_eq!(page.cursor(), 2);
    assert_eq!(page.top(), 0);
}

#[test]
fn the_cursor_stays_inside_the_rows_the_draw_reports() {
    let mut page = sample();
    page.set_shown(2);
    // a level opened after the report has the same window
    open(&mut page, "TRACK MANAGER");
    for row in 1..3 {
        assert_eq!(tap_down(&mut page), PageAction::Moved);
        assert_eq!(page.cursor(), row);
        assert!((page.top()..page.top() + 2).contains(&row), "row {row}");
    }
    assert_eq!(page.top(), 1);
    // a smaller box brings the window to the cursor
    page.set_shown(1);
    assert_eq!(page.top(), 2);
}

fn marks<'a>(page: &'a Page, label: &str) -> (ActionRow<'a>, Marks) {
    (0..page.count())
        .find_map(|r| match page.row(r) {
            Some(RowView::Action { row, marks, .. }) if row.label == label => Some((row, marks)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn rows_carry_keys_and_marks() {
    let mut page = sample();
    open(&mut page, "MANTRA");

    let (row, m) = marks(&page, "PREVIOUS MANTRA");
    assert!(m.has(Mark::Clash) && m.has(Mark::PageOnly));
    assert_eq!(m.first(), Some(Mark::Clash));
    assert_eq!(row.clashed_by, Some("TRACK MANAGER"));
    assert_eq!(marks(&page, "NEXT MANTRA").1.first(), Some(Mark::PageOnly));
    assert!(marks(&page, "RANDOM MANTRA").1.has(Mark::Stock));
    let mut page = sample();
    open(&mut page, "TRACK MANAGER");
    assert_eq!(keys_text(&page, "SOLO TRACK"), "TRK+TRIG1-16");
    assert_eq!(marks(&page, "NEXT TRACK").1.first(), None);
}

#[test]
fn yes_on_an_action_asks_the_source_to_capture() {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Changed);
    assert!(page.source().armed());
    assert_eq!(
        page.note(),
        Note::Capturing {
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
fn yes_on_an_action_changes_nothing_when_the_source_cannot_keep_a_change() {
    let mut page = ShortcutsPage::new(FakeSource::sample().unable_to_change());
    on(&mut page, "NEXT TRACK");
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Consumed);
    assert!(!page.source().armed());
    assert_eq!(page.note(), Note::None);
    assert!(page.source().calls().is_empty());
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
}

#[test]
fn no_cancels_the_capture_and_keeps_the_keys() {
    let mut page = sample();
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    assert_eq!(tap(&mut page, Control::No), PageAction::Changed);
    assert!(!page.source().armed());
    assert_eq!(page.note(), Note::None);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    // a chord completed after the cancel is nobody's
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::UP));
    assert!(!page.poll());
    // NO on the actions goes back to the modules, NO there closes the page
    assert_eq!(tap(&mut page, Control::No), PageAction::Changed);
    assert_eq!(tap(&mut page, Control::No), PageAction::Close);
}

/// The page after `FUNC + press` was captured on NEXT TRACK.
fn captured(source: FakeSource, press: u32) -> Page {
    let mut page = ShortcutsPage::new(source);
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    page.source_mut().complete_chord(chord(keys::FUNC, press));
    assert!(page.poll());
    page
}

fn saves(page: &Page) -> Vec<Scope> {
    page.source()
        .calls()
        .iter()
        .filter_map(|c| match c {
            Call::Rebind(_, _, scope) => Some(*scope),
            _ => None,
        })
        .collect()
}

fn choices(page: &Page) -> Vec<&str> {
    (0..page.count())
        .filter_map(|r| match page.row(r) {
            Some(RowView::Choice { name }) => Some(name),
            _ => None,
        })
        .collect()
}

#[test]
fn a_captured_chord_asks_where_to_save_with_every_project_first() {
    let mut page = captured(FakeSource::sample(), keys::UP);
    assert_eq!(page.choosing_keys().unwrap().as_str(), "FUNC+UP");
    assert_eq!(choices(&page), ["EVERY PROJECT", "THIS PROJECT"]);
    assert_eq!(page.cursor(), 0);
    assert!(saves(&page).is_empty());
    // polling again changes nothing
    assert!(!page.poll());
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Changed);
    assert_eq!(saves(&page), [Scope::Device]);
    assert!(page.choosing_keys().is_none());
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+UP");
    let Some(RowView::Action { marks, .. }) = page.row(page.cursor()) else {
        panic!("the cursor stays on the action")
    };
    assert!(marks.has(Mark::Changed));
}

#[test]
fn the_second_row_saves_for_this_project_and_no_drops_the_chord() {
    let mut page = captured(FakeSource::sample(), keys::UP);
    tap_down(&mut page);
    tap(&mut page, Control::Yes);
    assert_eq!(saves(&page), [Scope::Project]);
    let mut page = captured(FakeSource::sample(), keys::UP);
    assert_eq!(tap(&mut page, Control::No), PageAction::Changed);
    assert!(saves(&page).is_empty());
    assert_eq!(page.level(), Level::Actions);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
}

#[test]
fn with_no_project_service_the_chord_is_saved_for_every_project_at_once() {
    let page = captured(FakeSource::sample().without_project(), keys::UP);
    assert!(page.choosing_keys().is_none());
    assert_eq!(saves(&page), [Scope::Device]);
}

#[test]
fn a_change_that_is_not_saved_says_why_until_the_next_key() {
    let source = FakeSource::sample().refusing_changes(SaveRefusal::NoRoom);
    let mut page = captured(source, keys::UP);
    page.input(0, &key(Control::Yes, EventFlags::DOWN));
    page.input(0, &key(Control::Yes, EventFlags::TAP));
    assert_eq!(page.note(), Note::NotSaved(SaveRefusal::NoRoom));
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    // the release of a key still held does not clear it
    page.input(0, &key(Control::Yes, EventFlags::TAP));
    assert_eq!(page.note(), Note::NotSaved(SaveRefusal::NoRoom));
    tap_down(&mut page);
    assert_eq!(page.note(), Note::None);
}

#[test]
fn a_module_that_goes_while_the_page_asks_where_to_save_is_said() {
    let mut page = captured(FakeSource::sample(), keys::UP);
    page.source_mut().remove_module("TRACK MANAGER");
    assert!(page.poll());
    assert_eq!(page.note(), Note::NotSaved(SaveRefusal::ModuleGone));
    assert!(page.choosing_keys().is_none());
    assert!(saves(&page).is_empty());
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
    assert_eq!(page.note(), Note::None);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    assert_eq!(
        page.input(0, &key(Control::Up, EventFlags::DOWN)),
        PageAction::Consumed
    );
    assert!(!page.poll());
    assert_eq!(confirms(&page), 1);
}

#[test]
fn yes_on_the_confirm_goes_on_to_the_question_where_to_save() {
    let mut page = asked();
    assert!(page.answer(true));
    assert!(page.choosing_keys().is_some());
    // a repeat of the answer changes nothing
    assert!(!page.answer(true));
    tap(&mut page, Control::Yes);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+FLTR");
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
    // a late YES saves nothing
    assert!(!page.answer(true));
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    // the page takes keys again
    assert_eq!(tap_down(&mut page), PageAction::Moved);
}

#[test]
fn a_confirm_that_cannot_open_drops_the_keys_and_says_so() {
    let mut page = ShortcutsPage::new(FakeSource::sample().refusing_confirm());
    on(&mut page, "NEXT TRACK");
    tap(&mut page, Control::Yes);
    page.source_mut()
        .complete_chord(chord(keys::FUNC, keys::FLTR));
    assert!(page.poll());
    assert_eq!(confirms(&page), 1);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    assert_eq!(page.note(), Note::NotSaved(SaveRefusal::DialogOpen));
    assert!(!page.answer(true));
    assert_eq!(tap_down(&mut page), PageAction::Moved);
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
fn func_no_on_a_module_does_nothing() {
    let mut page = sample();
    assert_eq!(func_tap(&mut page, Control::No), PageAction::Consumed);
    assert_eq!(page.level(), Level::Modules);
    assert!(page.source().calls().is_empty());
}

#[test]
fn the_cursor_stays_on_its_action_when_a_module_goes() {
    let mut page = sample();
    on(&mut page, "RETRIGGER LFO");
    assert_eq!(page.cursor(), 0);
    page.source_mut().remove_module("MANTRA");
    assert!(page.poll());
    assert_eq!(page.level(), Level::Actions);
    assert_eq!(page.open_module_name(), Some("LFO"));
    let Some(RowView::Action { row, .. }) = page.row(page.cursor()) else {
        panic!("on an action")
    };
    assert_eq!(row.id, ActionId(8));
    // back on the list, LFO is the second of the two modules left
    tap(&mut page, Control::No);
    assert_eq!(page.cursor(), 1);
    assert_eq!(page.count(), 2);
}

#[test]
fn the_cursor_of_the_modules_keeps_its_module_when_an_earlier_one_goes() {
    let mut page = sample();
    tap_down(&mut page);
    assert_eq!(module(&page, page.cursor()).0, "MANTRA");
    page.source_mut().remove_module("TRACK MANAGER");
    assert!(page.poll());
    assert_eq!(
        (page.cursor(), module(&page, page.cursor()).0),
        (0, "MANTRA")
    );
}

#[test]
fn the_cursor_of_the_modules_goes_to_the_nearest_row_when_its_module_goes() {
    let mut page = sample();
    tap_down(&mut page);
    tap_down(&mut page);
    assert_eq!(module(&page, page.cursor()).0, "LFO");
    page.source_mut().remove_module("LFO");
    assert!(page.poll());
    assert_eq!(
        (page.cursor(), module(&page, page.cursor()).0),
        (1, "MANTRA")
    );
}

#[test]
fn the_page_goes_back_to_the_modules_when_the_open_action_is_gone() {
    let mut page = sample();
    on(&mut page, "NEXT MANTRA");
    page.source_mut().remove_module("MANTRA");
    assert!(page.poll());
    assert_eq!(page.level(), Level::Modules);
    assert_eq!(page.count(), 2);
    assert!(page.cursor() < 2);
}

#[test]
fn an_empty_list_has_no_rows_and_yes_does_nothing() {
    let mut page = ShortcutsPage::new(FakeSource::empty());
    assert_eq!(page.count(), 0);
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Unhandled);
    assert!(!page.source().armed());
}

#[test]
fn a_refused_capture_leaves_the_page_browsing_and_the_bottom_line_says_so() {
    let mut page = ShortcutsPage::new(FakeSource::sample().refusing_capture());
    on(&mut page, "NEXT TRACK");
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Changed);
    assert!(!page.source().armed());
    assert_eq!(page.note(), Note::NothingChanged);
    assert_eq!(keys_text(&page, "NEXT TRACK"), "FUNC+RIGHT");
    // the next key clears the line and acts as it always does
    tap_down(&mut page);
    assert_eq!(page.note(), Note::None);
}

/// The page after `FUNC + UP` was captured on NEXT TRACK and saved on the row `down` rows under EVERY PROJECT.
fn saved(source: FakeSource, down: usize) -> Page {
    let mut page = captured(source, keys::UP);
    for _ in 0..down {
        tap_down(&mut page);
    }
    tap(&mut page, Control::Yes);
    page
}

/// Records `FUNC + press` for the action under the cursor and saves it for every project.
fn record_for_every_project(page: &mut Page, press: u32) {
    tap(page, Control::Yes);
    page.source_mut().complete_chord(chord(keys::FUNC, press));
    page.poll();
    tap(page, Control::Yes);
}

#[test]
fn a_change_for_this_project_asks_to_save_the_project_until_the_next_key() {
    let mut page = saved(FakeSource::sample(), 1);
    assert_eq!(page.note(), Note::SaveProject);
    // the release of a key still held does not clear it
    page.input(0, &key(Control::Yes, EventFlags::TAP));
    assert_eq!(page.note(), Note::SaveProject);
    tap_down(&mut page);
    assert_eq!(page.note(), Note::None);
}

#[test]
fn a_change_for_every_project_that_drops_the_projects_entry_asks_to_save_the_project() {
    let mut page = saved(FakeSource::sample(), 1);
    record_for_every_project(&mut page, keys::DOWN);
    assert_eq!(page.note(), Note::SaveProject);
}

#[test]
fn a_reset_that_wrote_the_project_asks_to_save_the_project() {
    let mut page = saved(FakeSource::sample(), 1);
    func_tap(&mut page, Control::No);
    assert_eq!(page.note(), Note::SaveProject);
}

#[test]
fn a_change_on_the_device_alone_shows_nothing() {
    let mut page = saved(FakeSource::sample(), 0);
    assert_eq!(page.note(), Note::None);
    func_tap(&mut page, Control::No);
    assert_eq!(page.note(), Note::None);
}

#[test]
fn a_change_the_project_kept_out_of_says_that_and_not_to_save_it() {
    let source = FakeSource::sample().refusing_changes(SaveRefusal::NotHere);
    let page = saved(source, 0);
    assert_eq!(page.note(), Note::NotSaved(SaveRefusal::NotHere));
}
