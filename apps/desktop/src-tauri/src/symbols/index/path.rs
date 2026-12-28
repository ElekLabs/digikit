//! How a parameter reaches the sound, as far as facts go: the function that loads it, the functions seen to
//! work state out from it in order of time, and the sound when one was seen to change the signal.

use std::collections::BTreeSet;

use rusqlite::Connection;
use serde::Serialize;

use super::{
    FunctionRef, ParameterRef,
    function::Read,
    responds::{How, Responder, Response, responders},
    source::Source,
};

/// The most functions that derive state a path draws; the rest is counted.
const DERIVERS: usize = 4;

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Role {
    Reads,
    Derives,
    Signal,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Step {
    #[serde(flatten)]
    pub(crate) function: FunctionRef,
    pub(crate) role: Role,
    pub(crate) first_ms: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Path {
    pub(crate) parameter: ParameterRef,
    pub(crate) steps: Vec<Step>,
    /// Functions that derive state from it and are not drawn.
    pub(crate) more: usize,
    /// A function was seen to change the signal with it.
    pub(crate) sound: bool,
    /// The number of cases that the observed parts rest on; 0 when nothing here was observed.
    pub(crate) tests: usize,
}

/// The path through `entry`, of the first parameter it reads, else of the first it responds to.
pub(super) fn path(
    source: &Source,
    db: &Connection,
    entry: i64,
    reads: &[Read],
    responds: &[Response],
) -> rusqlite::Result<Option<Path>> {
    let parameter = reads
        .first()
        .map(|read| &read.parameter)
        .or_else(|| responds.first().map(|response| &response.parameter));
    let Some(parameter) = parameter else {
        return Ok(None);
    };
    let mut steps = Vec::new();

    // The function itself where it loads the word, else the first that does.
    let mut readers = db.prepare(
        "SELECT entry FROM x_reads WHERE parameter_id = ?1 ORDER BY entry <> ?2, entry LIMIT 1",
    )?;
    let mut rows = readers.query((&parameter.id, entry))?;
    let reader: Option<i64> = rows.next()?.map(|row| row.get(0)).transpose()?;
    if let Some(reader) = reader {
        steps.push(Step {
            function: source.function_ref(reader)?,
            role: Role::Reads,
            first_ms: None,
        });
    }

    let step = |found: Responder, role| Step {
        function: found.function,
        role,
        first_ms: found.first_ms,
    };
    let mut derivers = responders(source, db, &parameter.id, How::Derives)?;
    derivers.retain(|found| Some(found.function.entry) != reader);
    let mut more = 0;
    for (index, found) in derivers.into_iter().enumerate() {
        // the function of the page is drawn wherever it stands
        if index < DERIVERS || found.function.entry == entry {
            steps.push(step(found, Role::Derives));
        } else {
            more += 1;
        }
    }

    let signal = responders(source, db, &parameter.id, How::Signal)?;
    let sound = !signal.is_empty();
    if steps.iter().all(|drawn| drawn.function.entry != entry)
        && let Some(own) = signal
            .into_iter()
            .find(|found| found.function.entry == entry)
    {
        steps.push(step(own, Role::Signal));
    }

    Ok(Some(Path {
        tests: cases(db, &parameter.id, &steps, sound)?,
        parameter: parameter.clone(),
        steps,
        more,
        sound,
    }))
}

/// The cases behind the drawn observations and the sound.
fn cases(db: &Connection, id: &str, steps: &[Step], sound: bool) -> rusqlite::Result<usize> {
    let drawn: BTreeSet<i64> = steps
        .iter()
        .filter(|step| !matches!(step.role, Role::Reads))
        .map(|step| step.function.entry)
        .collect();
    let mut stmt =
        db.prepare("SELECT entry, how, case_id FROM x_responds WHERE parameter_id = ?1")?;
    let mut rows = stmt.query([id])?;
    let mut cases = BTreeSet::new();
    while let Some(row) = rows.next()? {
        let entry: Option<i64> = row.get(0)?;
        let how: String = row.get(1)?;
        if entry.is_some_and(|entry| drawn.contains(&entry)) || (sound && how == "signal") {
            cases.insert(row.get::<_, String>(2)?);
        }
    }
    Ok(cases.len())
}
