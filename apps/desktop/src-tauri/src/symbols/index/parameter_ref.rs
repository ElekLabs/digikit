use rusqlite::Row;
use serde::Serialize;

/// A parameter as a list or a link names it.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ParameterRef {
    pub(crate) id: String,
    pub(crate) page: String,
    pub(crate) name: String,
    pub(crate) scope: String,
}

impl ParameterRef {
    /// From a row that starts with `id, page, name, scope` of `x_parameter`.
    pub(super) fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            page: row.get(1)?,
            name: row.get(2)?,
            scope: row.get(3)?,
        })
    }
}
