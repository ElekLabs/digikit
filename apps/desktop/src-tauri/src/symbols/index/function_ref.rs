use rusqlite::Row;
use serde::Serialize;

use super::Processor;

/// A function as a list or a link names it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FunctionRef {
    pub(crate) cpu: Processor,
    pub(crate) entry: i64,
    pub(crate) name: Option<String>,
    pub(crate) name_source: Option<String>,
}

impl FunctionRef {
    /// From a row that starts with `entry, name, name_source` of `x_function`.
    pub(super) fn from_row(cpu: Processor, row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            cpu,
            entry: row.get(0)?,
            name: row.get(1)?,
            name_source: row.get(2)?,
        })
    }

    /// A function that the database says nothing about.
    pub(super) fn unnamed(cpu: Processor, entry: i64) -> Self {
        Self {
            cpu,
            entry,
            name: None,
            name_source: None,
        }
    }
}
