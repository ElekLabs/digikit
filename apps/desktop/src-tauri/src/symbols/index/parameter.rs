use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::{
    FirmwareIndex, FunctionRef, ParameterRef,
    parameter_path::{Facts, ParameterPath},
    release_database::ReleaseDatabase,
    response::{How, Responder, responders},
    sql_error,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Parameter {
    #[serde(flatten)]
    pub(crate) parameter: ParameterRef,
    pub(crate) short: Option<String>,
    pub(crate) alias: Option<String>,
    pub(crate) readers: Vec<FunctionRef>,
    pub(crate) readers_note: Option<String>,
    /// Seen to work state out from it, the earliest first.
    pub(crate) derives: Vec<Responder>,
    /// Seen to change the signal with it.
    pub(crate) signal: Vec<Responder>,
    /// Why nothing could be looked at, when both lists are empty for that reason.
    pub(crate) responds_note: Option<String>,
    pub(crate) path: Option<ParameterPath>,
}

impl FirmwareIndex {
    /// None when no ready database has the parameter. The DSP database says who reads it.
    pub(crate) fn parameter(&self, id: &str) -> Result<Option<Parameter>, String> {
        let mut found: Option<Parameter> = None;
        for database in [&self.sharc, &self.coldfire] {
            let Some(db) = database.ready() else { continue };
            let Some((parameter, short, alias)) = row(db, id).map_err(sql_error)? else {
                continue;
            };
            let page = found.get_or_insert_with(|| Parameter {
                parameter,
                short,
                alias,
                readers: Vec::new(),
                readers_note: None,
                derives: Vec::new(),
                signal: Vec::new(),
                responds_note: None,
                path: None,
            });
            for entry in readers(db, id).map_err(sql_error)? {
                page.readers
                    .push(database.function_ref(entry).map_err(sql_error)?);
            }
            page.derives
                .extend(responders(database, db, id, How::Derives).map_err(sql_error)?);
            page.signal
                .extend(responders(database, db, id, How::Signal).map_err(sql_error)?);
        }
        if let Some(page) = found.as_mut() {
            if page.readers.is_empty() {
                page.readers_note = self.why_dsp(ReleaseDatabase::why_no_reads);
            }
            if page.derives.is_empty() && page.signal.is_empty() {
                page.responds_note = self.why_dsp(ReleaseDatabase::why_no_responses);
            }
            if let Some(db) = self.sharc.ready() {
                let facts = Facts::of(&self.sharc, db, id).map_err(sql_error)?;
                page.path = ParameterPath::through(None, page.parameter.clone(), facts);
            }
        }
        Ok(found)
    }

    /// Why the DSP database gave no rows; none when it looked and found none.
    fn why_dsp(&self, why: fn(&ReleaseDatabase) -> Option<String>) -> Option<String> {
        match self.sharc.ready() {
            Some(_) => why(&self.sharc),
            None => Some("No DSP database. Nothing was looked at.".into()),
        }
    }
}

type Row = (ParameterRef, Option<String>, Option<String>);

fn row(db: &Connection, id: &str) -> rusqlite::Result<Option<Row>> {
    db.query_row(
        "SELECT id, page, name, scope, short, alias FROM x_parameter WHERE id = ?1",
        [id],
        |row| Ok((ParameterRef::from_row(row)?, row.get(4)?, row.get(5)?)),
    )
    .optional()
}

pub(super) fn readers(db: &Connection, id: &str) -> rusqlite::Result<Vec<i64>> {
    let mut stmt =
        db.prepare("SELECT DISTINCT entry FROM x_reads WHERE parameter_id = ?1 ORDER BY entry")?;
    let rows = stmt.query_map([id], |row| row.get(0))?;
    rows.collect()
}
