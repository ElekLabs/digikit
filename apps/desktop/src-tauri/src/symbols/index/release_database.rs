use std::{collections::HashMap, path::PathBuf};

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::{FunctionRef, Processor, release::dsp_peer, short_name::ShortNames};
use crate::symbols::{PortFingerprint, database::open_read_only};

/// The `views_version` this reader understands (tools/firmware/reader_views.py `VERSION`).
const VIEWS_VERSION: &str = "3";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DatabaseState {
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
pub(crate) struct DatabaseStatus {
    pub(crate) cpu: Processor,
    pub(crate) path: String,
    pub(crate) state: DatabaseState,
    pub(crate) message: Option<String>,
    pub(crate) command: Option<String>,
    pub(crate) build_date: Option<String>,
}

pub(super) struct ReleaseDatabase {
    status: DatabaseStatus,
    db: Option<Connection>,
    meta: HashMap<String, String>,
    short_names: ShortNames,
    revision: String,
}

impl ReleaseDatabase {
    pub(super) fn open(
        port: &PortFingerprint,
        cpu: Processor,
        chosen: Option<PathBuf>,
        default: PathBuf,
    ) -> Self {
        let other = chosen.as_ref().is_some_and(|path| *path != default);
        let path = chosen.unwrap_or_else(|| default.clone());
        let mut status = DatabaseStatus {
            cpu,
            path: path.display().to_string(),
            state: DatabaseState::Ready,
            message: None,
            command: None,
            build_date: None,
        };
        // before the snapshot: a change in between shows as a new revision on the next question
        let revision = revision(&path);
        match check(port, cpu, &path) {
            Ok((db, meta)) => {
                status.build_date = meta.get("build_date").filter(|d| !d.is_empty()).cloned();
                // without them the names read in full, and the next question says what is wrong
                let short_names = ShortNames::of(&names(&db).unwrap_or_default());
                Self {
                    short_names,
                    status,
                    db: Some(db),
                    meta,
                    revision,
                }
            }
            Err((state, message)) => {
                status.command = command(port, cpu, state, &status.path);
                status.state = state;
                status.message = Some(match state {
                    // the command builds the default file, not the one that was checked
                    DatabaseState::Missing | DatabaseState::WrongRelease if other => format!(
                        "{message} Firmware settings chose this file. The command builds {} \
                         instead: then choose Use Default there.",
                        default.display()
                    ),
                    _ => message,
                });
                Self {
                    status,
                    db: None,
                    meta: HashMap::new(),
                    short_names: ShortNames::default(),
                    revision,
                }
            }
        }
    }

    pub(super) fn status(&self) -> &DatabaseStatus {
        &self.status
    }

    pub(super) fn cpu(&self) -> Processor {
        self.status.cpu
    }

    pub(super) fn ready(&self) -> Option<&Connection> {
        self.db.as_ref()
    }

    /// The connection, or why there is none.
    pub(super) fn db(&self) -> Result<&Connection, String> {
        self.ready()
            .ok_or_else(|| self.status.message.clone().unwrap_or_default())
    }

    /// Whether the database says that it does not have a part of the views.
    pub(super) fn is_missing(&self, part: &str) -> bool {
        self.meta.contains_key(&format!("missing:{part}"))
    }

    pub(super) fn short_name(&self, name: &str) -> Option<String> {
        self.short_names.get(name).map(str::to_string)
    }

    /// The state of the file on disk when it was opened.
    pub(super) fn revision(&self) -> &str {
        &self.revision
    }

    pub(super) fn function_ref(&self, entry: i64) -> rusqlite::Result<FunctionRef> {
        let cpu = self.cpu();
        let found = match self.ready() {
            Some(db) => db
                .prepare_cached(&format!(
                    "SELECT {} FROM x_function f WHERE f.entry = ?1",
                    FunctionRef::COLUMNS
                ))?
                .query_row([entry], |row| FunctionRef::from_row(self, row))
                .optional()?,
            None => None,
        };
        Ok(found.unwrap_or_else(|| FunctionRef::unnamed(cpu, entry)))
    }
}

fn names(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = db.prepare("SELECT name FROM x_function WHERE name IS NOT NULL")?;
    let rows = stmt.query_map([], |row| row.get(0))?;
    rows.collect()
}

type Failure = (DatabaseState, String);

fn check(
    port: &PortFingerprint,
    cpu: Processor,
    path: &std::path::Path,
) -> Result<(Connection, HashMap<String, String>), Failure> {
    if !path.is_file() {
        return Err((DatabaseState::Missing, "No database at this path.".into()));
    }
    let unreadable =
        |e: rusqlite::Error| (DatabaseState::Unreadable, format!("Cannot read it: {e}"));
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
                DatabaseState::NoViews,
                "An older build made this database: it has no reader views.".into(),
            )
        } else {
            (
                DatabaseState::Unreadable,
                "This is no firmware database.".into(),
            )
        });
    }
    let meta = read_meta(&db).map_err(unreadable)?;
    let value = |key: &str| meta.get(key).map(String::as_str).unwrap_or_default();
    if value("views_version") != VIEWS_VERSION {
        return Err((
            DatabaseState::OtherVersion,
            format!(
                "Its reader views have version {}; this app reads version {VIEWS_VERSION}.",
                value("views_version")
            ),
        ));
    }
    if meta.contains_key("stale") {
        return Err((
            DatabaseState::Stale,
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
            DatabaseState::WrongRelease,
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

/// The size and time of the database and of its write-ahead log.
fn revision(path: &std::path::Path) -> String {
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    [path, wal.as_path()]
        .map(|file| match std::fs::metadata(file) {
            Ok(meta) => format!("{}@{:?}", meta.len(), meta.modified().ok()),
            Err(_) => String::new(),
        })
        .join(" ")
}

fn read_meta(db: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut stmt = db.prepare("SELECT key, value FROM x_meta")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

/// The command, run from the repository root, that makes the database ready.
fn command(
    port: &PortFingerprint,
    cpu: Processor,
    state: DatabaseState,
    path: &str,
) -> Option<String> {
    match state {
        DatabaseState::Ready | DatabaseState::Unreadable => None,
        DatabaseState::Missing | DatabaseState::WrongRelease => build_command(port, cpu),
        // a DSP catalog from before these views names functions from AI notes: it is built again
        DatabaseState::NoViews | DatabaseState::OtherVersion if cpu == Processor::Sharc => {
            build_command(port, cpu)
        }
        DatabaseState::NoViews | DatabaseState::OtherVersion | DatabaseState::Stale => {
            Some(format!(
                "uv run python -m tools.firmware.add_reader_views '{}'",
                path.replace('\'', r"'\''")
            ))
        }
    }
}

fn build_command(port: &PortFingerprint, cpu: Processor) -> Option<String> {
    let core = match cpu {
        Processor::Sharc => format!("dsp --other {}", dsp_peer(port)?),
        Processor::Coldfire => "main".into(),
    };
    Some(format!(
        "uv run python -m tools.coldfire.fw build --device {} --firmware {} --core {core}",
        port.device, port.firmware
    ))
}
