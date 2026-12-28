//! What a function was seen to respond to (`x_responds`). It is an observation, not a load: nothing here
//! says where a value comes from.

use std::collections::BTreeSet;

use rusqlite::{Connection, Row, types::Type};
use serde::Serialize;

use super::{FunctionRef, ParameterRef, release_database::ReleaseDatabase};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum How {
    /// It writes only values that then hold still: parameter state.
    Derives,
    /// It writes values that keep changing.
    Signal,
}

impl How {
    fn key(self) -> &'static str {
        match self {
            How::Derives => "derives",
            How::Signal => "signal",
        }
    }
}

/// A parameter that a function responds to.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Response {
    #[serde(flatten)]
    pub(crate) parameter: ParameterRef,
    pub(crate) how: How,
    /// The earliest of the cases; none when no case measured it.
    pub(crate) first_ms: Option<f64>,
}

/// A function that responds to a parameter.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Responder {
    #[serde(flatten)]
    pub(crate) function: FunctionRef,
    /// The earliest of the cases; none when no case measured it.
    pub(crate) first_ms: Option<f64>,
    /// The cases that saw it.
    #[serde(skip)]
    pub(crate) cases: BTreeSet<String>,
}

/// What `entry` responds to: derived state first, each by time.
pub(super) fn responses(db: &Connection, entry: i64) -> rusqlite::Result<Vec<Response>> {
    let mut stmt = db.prepare_cached(
        "SELECT p.id, p.page, p.name, p.scope, r.how, min(r.first_ms) AS first \
         FROM x_responds r JOIN x_parameter p ON p.id = r.parameter_id WHERE r.entry = ?1 \
         GROUP BY p.id, r.how ORDER BY r.how, first IS NULL, first, p.page, p.name",
    )?;
    let rows = stmt.query_map([entry], |row| {
        Ok(Response {
            parameter: ParameterRef::from_row(row)?,
            how: how(row, 4)?,
            first_ms: row.get(5)?,
        })
    })?;
    rows.collect()
}

/// The functions that respond to a parameter as `how` says, the earliest first.
pub(super) fn responders(
    database: &ReleaseDatabase,
    db: &Connection,
    id: &str,
    how: How,
) -> rusqlite::Result<Vec<Responder>> {
    let mut stmt = db.prepare_cached(
        "SELECT entry, first_ms, case_id FROM x_responds \
         WHERE parameter_id = ?1 AND how = ?2 AND entry IS NOT NULL \
         ORDER BY first_ms IS NULL, first_ms, entry",
    )?;
    let mut rows = stmt.query([id, how.key()])?;
    let mut found: Vec<Responder> = Vec::new();
    while let Some(row) = rows.next()? {
        let entry: i64 = row.get(0)?;
        let case: String = row.get(2)?;
        // the first row of a function has its earliest time
        match found.iter_mut().find(|known| known.function.entry == entry) {
            Some(known) => {
                known.cases.insert(case);
            }
            None => found.push(Responder {
                function: database.function_ref(entry)?,
                first_ms: row.get(1)?,
                cases: BTreeSet::from([case]),
            }),
        }
    }
    Ok(found)
}

fn how(row: &Row<'_>, column: usize) -> rusqlite::Result<How> {
    match row.get::<_, String>(column)?.as_str() {
        "derives" => Ok(How::Derives),
        "signal" => Ok(How::Signal),
        other => Err(rusqlite::Error::FromSqlConversionFailure(
            column,
            Type::Text,
            format!("unknown x_responds.how {other}").into(),
        )),
    }
}
