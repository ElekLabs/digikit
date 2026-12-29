use rusqlite::Row;
use serde::Serialize;

use super::{Processor, release::Release, release_database::ReleaseDatabase};

/// A function as a list or a link names it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FunctionRef {
    pub(crate) cpu: Processor,
    pub(crate) entry: i64,
    pub(crate) name: Option<String>,
    /// How the name reads where that is shorter (short_name.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) short_name: Option<String>,
    /// What the code looks like; only where there is no name.
    pub(crate) label: Option<String>,
    pub(crate) name_source: Option<String>,
    /// `sure` or `guess`.
    pub(crate) mark: Option<String>,
    /// The release of the image that the name was taken from.
    pub(crate) carried_from: Option<Release>,
}

impl FunctionRef {
    /// The columns of `x_function f` that `from_row` reads, first in a row.
    pub(super) const COLUMNS: &str =
        "f.entry, f.name, f.label, f.name_source, f.mark, f.carried_from_release";

    pub(super) fn from_row(database: &ReleaseDatabase, row: &Row<'_>) -> rusqlite::Result<Self> {
        let name: Option<String> = row.get(1)?;
        let release: Option<String> = row.get(5)?;
        Ok(Self {
            cpu: database.cpu(),
            entry: row.get(0)?,
            short_name: name.as_deref().and_then(|name| database.short_name(name)),
            name,
            label: row.get(2)?,
            name_source: row.get(3)?,
            mark: row.get(4)?,
            carried_from: release.as_deref().map(Release::of),
        })
    }

    /// A function that the database says nothing about.
    pub(super) fn unnamed(cpu: Processor, entry: i64) -> Self {
        Self {
            cpu,
            entry,
            name: None,
            short_name: None,
            label: None,
            name_source: None,
            mark: None,
            carried_from: None,
        }
    }
}
