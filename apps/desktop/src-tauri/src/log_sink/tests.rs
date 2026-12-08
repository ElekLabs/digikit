use std::sync::{Arc, Mutex};

use log::Level;

use super::*;

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Vec<Entry>>>);

impl Emit for Fake {
    fn emit(&self, entry: &Entry) {
        self.0.lock().unwrap().push(entry.clone());
    }
}

fn entry(text: &str) -> Entry {
    Entry::new("workspace", Level::Info, text)
}

fn texts(page: &Fake) -> Vec<String> {
    page.0
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.text.clone())
        .collect()
}

#[test]
fn the_page_gets_the_tail_in_order_and_then_each_new_entry() {
    let sink = Sink::default();
    sink.send(entry("one"));
    sink.send(entry("two"));
    let page = Fake::default();
    sink.attach(Box::new(page.clone()));
    sink.send(entry("three"));
    assert_eq!(texts(&page), ["one", "two", "three"]);
}

#[test]
fn a_reloaded_page_gets_the_whole_tail_again() {
    let sink = Sink::default();
    sink.send(entry("one"));
    let first = Fake::default();
    sink.attach(Box::new(first.clone()));
    sink.send(entry("two"));
    let reloaded = Fake::default();
    sink.attach(Box::new(reloaded.clone()));
    sink.send(entry("three"));
    assert_eq!(texts(&reloaded), ["one", "two", "three"]);
    // the page that was replaced hears no more
    assert_eq!(texts(&first), ["one", "two"]);
}

#[test]
fn the_tail_keeps_the_newest_entries_and_a_replay_says_how_many_went() {
    let sink = Sink::default();
    for n in 0..BUFFER_CAP + 3 {
        sink.send(entry(&n.to_string()));
    }
    let page = Fake::default();
    sink.attach(Box::new(page.clone()));
    let got = texts(&page);
    assert_eq!(got.len(), BUFFER_CAP + 1);
    assert_eq!(got[0], "3 earlier entries were dropped.");
    assert_eq!(got[1], "3");
    assert_eq!(got[BUFFER_CAP], (BUFFER_CAP + 2).to_string());
}

#[test]
fn our_crates_have_a_source_and_a_library_has_none() {
    assert_eq!(source_of("workspace"), Some("workspace"));
    assert_eq!(source_of("digiemu_desktop::workspace::save"), Some("app"));
    assert_eq!(source_of("digi_control::session"), Some("emulator"));
    assert_eq!(source_of("tauri::manager"), None);
}

#[test]
fn an_entry_has_the_source_level_and_the_lines_of_the_message() {
    let e = Entry::new("firmware", Level::Warn, "first\nsecond\nthird\n");
    assert_eq!(
        serde_json::to_value(&e).unwrap(),
        serde_json::json!({"source": "firmware", "level": "warn", "text": "first", "detail": "second\nthird"})
    );
    let plain = Entry::new("app", Level::Trace, "one line");
    assert_eq!(
        serde_json::to_value(&plain).unwrap(),
        serde_json::json!({"source": "app", "level": "debug", "text": "one line"})
    );
}
