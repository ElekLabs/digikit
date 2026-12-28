use std::{collections::HashMap, path::PathBuf};

use rusqlite::Connection;
use serde::Serialize;

use super::{FunctionRef, Processor};
use crate::symbols::{PortFingerprint, database::open_read_only};

/// The `views_version` this reader understands (tools/firmware/reader_views.py `VERSION`).
const VIEWS_VERSION: &str = "1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    Ready,
    Missing,
    Unreadable,
    NoViews,
    OtherVersion,
    Stale,
    WrongRelease,
}

/// What the page shows about one database. A database that is not ready says why and, when a command
/// of the repository fixes it, which.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Database {
    pub(crate) cpu: Processor,
    pub(crate) path: String,
    pub(crate) state: State,
    pub(crate) message: Option<String>,
    pub(crate) command: Option<String>,
    pub(crate) build_date: Option<String>,
}

pub(super) struct Source {
    database: Database,
    db: Option<Connection>,
    meta: HashMap<String, String>,
}

impl Source {
    pub(super) fn open(
        port: &PortFingerprint,
        cpu: Processor,
        chosen: Option<PathBuf>,
        default: PathBuf,
    ) -> Self {
        let other = chosen.as_ref().is_some_and(|path| *path != default);
        let path = chosen.unwrap_or_else(|| default.clone());
        let mut database = Database {
            cpu,
            path: path.display().to_string(),
            state: State::Ready,
            message: None,
            command: None,
            build_date: None,
        };
        match check(port, cpu, &path) {
            Ok((db, meta)) => {
                database.build_date = meta.get("build_date").filter(|d| !d.is_empty()).cloned();
                Self {
                    database,
                    db: Some(db),
                    meta,
                }
            }
            Err((state, message)) => {
                database.command = command(port, cpu, state, &database.path);
                database.state = state;
                database.message = Some(match state {
                    // the command builds the default file, not the one that was checked
                    State::Missing | State::WrongRelease if other => format!(
                        "{message} Firmware settings chose this file. The command builds {} \
                         instead: then choose Use Default there.",
                        default.display()
                    ),
                    _ => message,
                });
                Self {
                    database,
                    db: None,
                    meta: HashMap::new(),
                }
            }
        }
    }

    pub(super) fn database(&self) -> &Database {
        &self.database
    }

    pub(super) fn cpu(&self) -> Processor {
        self.database.cpu
    }

    pub(super) fn ready(&self) -> Option<&Connection> {
        self.db.as_ref()
    }

    /// The connection, or why there is none.
    pub(super) fn db(&self) -> Result<&Connection, String> {
        self.ready()
            .ok_or_else(|| self.database.message.clone().unwrap_or_default())
    }

    /// Why a part of the views is empty, as the database says it.
    pub(super) fn missing(&self, part: &str) -> Option<String> {
        self.meta.get(&format!("missing:{part}")).cloned()
    }

    pub(super) fn function_ref(&self, entry: i64) -> rusqlite::Result<FunctionRef> {
        let mut found = FunctionRef {
            cpu: self.cpu(),
            entry,
            name: None,
            name_source: None,
        };
        if let Some(db) = self.ready() {
            let mut stmt =
                db.prepare_cached("SELECT name, name_source FROM x_function WHERE entry = ?1")?;
            let mut rows = stmt.query([entry])?;
            if let Some(row) = rows.next()? {
                found.name = row.get(0)?;
                found.name_source = row.get(1)?;
            }
        }
        Ok(found)
    }
}

type Failure = (State, String);

fn check(
    port: &PortFingerprint,
    cpu: Processor,
    path: &std::path::Path,
) -> Result<(Connection, HashMap<String, String>), Failure> {
    if !path.is_file() {
        return Err((State::Missing, "No database at this path.".into()));
    }
    let unreadable = |e: rusqlite::Error| (State::Unreadable, format!("Cannot read it: {e}"));
    let db = open_read_only(path).map_err(unreadable)?;
    // One snapshot for the check and every query of the answer; it ends when the connection closes.
    db.execute_batch("BEGIN").map_err(unreadable)?;
    let has = |name: &str| -> rusqlite::Result<bool> {
        db.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = ?1)",
            [name],
            |row| row.get(0),
        )
    };
    if !has("x_meta").map_err(unreadable)? {
        return Err(if has("functions").map_err(unreadable)? {
            (
                State::NoViews,
                "An older build made this database: it has no reader views.".into(),
            )
        } else {
            (State::Unreadable, "This is no firmware database.".into())
        });
    }
    let meta = read_meta(&db).map_err(unreadable)?;
    let value = |key: &str| meta.get(key).map(String::as_str).unwrap_or_default();
    if value("views_version") != VIEWS_VERSION {
        return Err((
            State::OtherVersion,
            format!(
                "Its reader views have version {}; this app reads version {VIEWS_VERSION}.",
                value("views_version")
            ),
        ));
    }
    if meta.contains_key("stale") {
        return Err((
            State::Stale,
            "The database changed after its reader views were written.".into(),
        ));
    }
    let (kind, hash) = match cpu {
        Processor::Sharc => ("sharc", port.dsp),
        Processor::Coldfire => ("coldfire", Some(port.main)),
    };
    let same_image = hash.is_some_and(|h| h.eq_ignore_ascii_case(value("image_sha256").trim()));
    if value("cpu") != kind || value("release") != port.id || !same_image {
        return Err((
            State::WrongRelease,
            format!(
                "It was built from {} ({}), not from the {kind} image of {}.",
                value("release"),
                value("cpu"),
                port.id
            ),
        ));
    }
    Ok((db, meta))
}

fn read_meta(db: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut stmt = db.prepare("SELECT key, value FROM x_meta")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

/// The command, run from the repository root, that makes the database ready.
fn command(port: &PortFingerprint, cpu: Processor, state: State, path: &str) -> Option<String> {
    match state {
        State::Ready | State::Unreadable => None,
        State::Missing | State::WrongRelease => {
            let core = match cpu {
                Processor::Sharc => "dsp",
                Processor::Coldfire => "main",
            };
            Some(format!(
                "uv run python -m tools.coldfire.fw build --device {} --firmware {} --core {core}",
                port.device, port.firmware
            ))
        }
        State::NoViews | State::OtherVersion | State::Stale => Some(format!(
            "uv run python -m tools.firmware.add_reader_views '{}'",
            path.replace('\'', r"'\''")
        )),
    }
}
