//! The app's one log sink. Every message the desktop crate has goes through the `log` facade (`log::error!(target: "workspace", ...)`):
//! the sink prints each record to stderr and sends it to the page as one `app-log` event, where the Log panel shows it. The target of
//! the record names the Log source (`source_of`). Every record joins one bounded tail; the page that says it is ready (`app_log_ready`,
//! also after a reload) gets the whole tail, in order, and then the live records. The UI side is `apps/desktop/ui/src/log/app-log.ts`.
use std::{
    collections::VecDeque,
    io::Write,
    sync::{Mutex, PoisonError},
};

use log::{Level, LevelFilter, Log, Metadata, Record};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

/// The event the page listens to.
const EVENT: &str = "app-log";
/// The records kept for a page that attaches later or reloads; the oldest go first.
const BUFFER_CAP: usize = 500;
/// The record targets that are Log sources (the UI's `APP_SOURCES`); a record of a library's target goes to stderr only.
const SOURCES: [&str; 4] = ["app", "emulator", "firmware", "workspace"];

/// One record as the page gets it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Entry {
    source: String,
    level: &'static str,
    /// The first line of the message.
    text: String,
    /// The rest of a message of several lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl Entry {
    fn new(source: &str, level: Level, message: &str) -> Entry {
        let (text, detail) = match message.split_once('\n') {
            Some((first, rest)) => (
                first,
                Some(rest.trim_end().to_string()).filter(|d| !d.is_empty()),
            ),
            None => (message, None),
        };
        let level = match level {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "info",
            Level::Debug | Level::Trace => "debug",
        };
        Entry {
            source: source.into(),
            level,
            text: text.into(),
            detail,
        }
    }
}

/// Where the entries go once the page listens.
pub(crate) trait Emit: Send {
    fn emit(&self, entry: &Entry);
}

struct Window(AppHandle);

impl Emit for Window {
    fn emit(&self, entry: &Entry) {
        // an emit that fails has no page to tell
        let _ = self.0.emit(EVENT, entry);
    }
}

/// Every record kept for the page, and where the live ones go once it listens.
#[derive(Default)]
struct Tail {
    to: Option<Box<dyn Emit>>,
    /// The newest `BUFFER_CAP` entries, oldest first.
    kept: VecDeque<Entry>,
    /// How many entries the cap has dropped since the process started.
    dropped: usize,
}

#[derive(Default)]
pub(crate) struct Sink {
    tail: Mutex<Tail>,
}

impl Sink {
    /// Keep an entry in the tail and send it to the page when one listens.
    fn send(&self, entry: Entry) {
        let mut tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        if tail.kept.len() == BUFFER_CAP {
            tail.kept.pop_front();
            tail.dropped += 1;
        }
        tail.kept.push_back(entry.clone());
        if let Some(to) = &tail.to {
            to.emit(&entry);
        }
    }

    /// A page listens (its first load or a reload, which starts with an empty Log): it gets the whole tail, led by a note of the entries the
    /// cap dropped, then every new entry. The page that attached before is replaced.
    pub(crate) fn attach(&self, to: Box<dyn Emit>) {
        let mut tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        if tail.dropped > 0 {
            let note = format!("{} earlier entries were dropped.", tail.dropped);
            to.emit(&Entry::new("app", Level::Info, &note));
        }
        for entry in &tail.kept {
            to.emit(entry);
        }
        tail.to = Some(to);
    }
}

/// The Log source of a record's target: a source's own name, `app` for the desktop crate's modules, `emulator` for the other crates of this
/// repository (`own_crates`, from `Cargo.lock` by `build.rs`). A library's target has none: it goes to stderr only, from `warn` up.
fn source_of(target: &str) -> Option<&'static str> {
    if let Some(source) = SOURCES.iter().find(|s| **s == target) {
        return Some(source);
    }
    let krate = target.split("::").next().unwrap_or(target);
    if krate == "digiemu_desktop" {
        Some("app")
    } else if env!("DIGI_OWN_CRATES").split(',').any(|c| c == krate) {
        Some("emulator")
    } else {
        None
    }
}

impl Log for Sink {
    fn enabled(&self, metadata: &Metadata) -> bool {
        source_of(metadata.target()).is_some() || metadata.level() <= Level::Warn
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = record.args().to_string();
        // a closed stderr has nobody to tell
        let _ = writeln!(
            std::io::stderr(),
            "{} {}: {message}",
            record.level(),
            record.target()
        );
        if let Some(source) = source_of(record.target()) {
            self.send(Entry::new(source, record.level(), &message));
        }
    }

    fn flush(&self) {}
}

/// Make the sink the process's logger; call once, first in `main`. The returned sink is managed by the Tauri app (`attach`).
pub(crate) fn install() -> &'static Sink {
    let sink: &'static Sink = Box::leak(Box::default());
    // `main` calls this once; a second logger (a test harness) leaves the first
    if log::set_logger(sink).is_ok() {
        log::set_max_level(LevelFilter::Debug);
    }
    sink
}

/// The page listens to `app-log`: it gets the tail now.
#[tauri::command]
pub(crate) async fn app_log_ready(
    app: AppHandle,
    sink: State<'_, &'static Sink>,
) -> Result<(), String> {
    sink.attach(Box::new(Window(app)));
    Ok(())
}

#[cfg(test)]
mod tests;

/// Install the sink as the logger of a test process once, so a record a test reaches prints to stderr as in the app.
#[cfg(test)]
pub(crate) fn install_for_tests() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        install();
    });
}
