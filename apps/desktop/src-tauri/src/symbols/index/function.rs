use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::{
    FirmwareIndex, FunctionRef, ParameterRef, Processor,
    pair::Pair,
    parameter::readers,
    parameter_path::{Facts, ParameterPath},
    release_database::ReleaseDatabase,
    response::{How, Response, responders, responses},
    sql_error,
};

/// The most callers or callees a page lists; the rest is counted.
const LINKS: usize = 40;

#[derive(Debug, Serialize)]
pub(crate) struct Read {
    #[serde(flatten)]
    pub(crate) parameter: ParameterRef,
    pub(crate) how: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Link {
    #[serde(flatten)]
    pub(crate) function: FunctionRef,
    /// The number of places in the code that call or jump.
    pub(crate) sites: i64,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Links {
    pub(crate) functions: Vec<Link>,
    /// The functions the list leaves out.
    pub(crate) more: usize,
}

/// A call or jump to an address that lies in no known function.
#[derive(Debug, Serialize)]
pub(crate) struct Outside {
    pub(crate) address: i64,
    pub(crate) jump: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Evidence {
    pub(crate) kind: String,
    pub(crate) text: String,
    #[serde(rename = "ref")]
    pub(crate) reference: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Function {
    #[serde(flatten)]
    pub(crate) function: FunctionRef,
    pub(crate) name_mark: Option<String>,
    pub(crate) role: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) insns: Option<i64>,
    /// The instructions of one call in its own code, as estimated without running it.
    pub(crate) cost: Option<i64>,
    pub(crate) cost_note: Option<String>,
    pub(crate) path: Option<ParameterPath>,
    pub(crate) reads: Vec<Read>,
    pub(crate) reads_note: Option<String>,
    /// The parameters it was seen to respond to: those it works state out from first.
    pub(crate) responds: Vec<Response>,
    pub(crate) responds_note: Option<String>,
    pub(crate) callers: Links,
    /// Places that call it and lie in no known function.
    pub(crate) callers_outside: i64,
    pub(crate) callees: Links,
    pub(crate) outside: Vec<Outside>,
    pub(crate) unknown_calls: i64,
    pub(crate) unknown_jumps: i64,
    pub(crate) calls_note: Option<String>,
    pub(crate) pair: Option<Pair>,
    pub(crate) pair_note: Option<String>,
    pub(crate) evidence: Vec<Evidence>,
}

impl FirmwareIndex {
    /// None when the database has no function at `entry`.
    pub(crate) fn function(&self, cpu: Processor, entry: i64) -> Result<Option<Function>, String> {
        let database = self.database(cpu);
        let db = database.db()?;
        page(database, db, entry).map_err(sql_error)
    }
}

fn page(
    database: &ReleaseDatabase,
    db: &Connection,
    entry: i64,
) -> rusqlite::Result<Option<Function>> {
    let Some(mut page) = db
        .query_row(
            "SELECT entry, name, name_source, name_mark, role, text, insns, cost, pair_release, \
             pair_entry FROM x_function WHERE entry = ?1",
            [entry],
            |row| {
                let release: Option<String> = row.get(8)?;
                let pair_entry: Option<i64> = row.get(9)?;
                Ok(Function {
                    function: FunctionRef::from_row(database.cpu(), row)?,
                    name_mark: row.get(3)?,
                    role: row.get(4)?,
                    text: row.get(5)?,
                    insns: row.get(6)?,
                    cost: row.get(7)?,
                    pair: release
                        .zip(pair_entry)
                        .map(|(release, entry)| Pair::of(release, entry)),
                    cost_note: None,
                    path: None,
                    reads: Vec::new(),
                    reads_note: None,
                    responds: Vec::new(),
                    responds_note: None,
                    callers: Links::default(),
                    callers_outside: 0,
                    callees: Links::default(),
                    outside: Vec::new(),
                    unknown_calls: 0,
                    unknown_jumps: 0,
                    calls_note: None,
                    pair_note: None,
                    evidence: Vec::new(),
                })
            },
        )
        .optional()?
    else {
        return Ok(None);
    };
    if page.cost.is_none() {
        page.cost_note = database
            .missing("x_function.cost")
            .or_else(|| Some("a loop count is not a constant".into()));
    }
    if page.pair.is_none() {
        page.pair_note = database.missing("x_function.pair_entry");
    }
    page.reads = reads(db, entry)?;
    if page.reads.is_empty() {
        page.reads_note = database.missing("x_reads");
    }
    page.responds = responses(db, entry)?;
    if page.responds.is_empty() {
        page.responds_note = database.missing("x_responds");
    }
    page.callers = links(
        database,
        db,
        "SELECT from_entry, count(DISTINCT site) FROM x_edge \
         WHERE to_entry = ?1 AND from_entry IS NOT NULL GROUP BY from_entry ORDER BY from_entry",
        entry,
    )?;
    page.callers_outside = count(
        db,
        "SELECT count(DISTINCT site) FROM x_edge WHERE to_entry = ?1 AND from_entry IS NULL",
        entry,
    )?;
    page.callees = links(
        database,
        db,
        "SELECT to_entry, count(DISTINCT site) FROM x_edge \
         WHERE from_entry = ?1 AND to_entry IS NOT NULL GROUP BY to_entry ORDER BY min(site)",
        entry,
    )?;
    page.outside = outside(db, entry)?;
    page.unknown_calls = count(
        db,
        "SELECT count(DISTINCT site) FROM x_edge \
         WHERE from_entry = ?1 AND to_entry IS NULL AND to_addr IS NULL AND kind IN ('call', 'indirect_call')",
        entry,
    )?;
    page.unknown_jumps = count(
        db,
        "SELECT count(DISTINCT site) FROM x_edge \
         WHERE from_entry = ?1 AND to_entry IS NULL AND to_addr IS NULL AND kind IN ('jump', 'indirect_jump')",
        entry,
    )?;
    page.calls_note = database
        .missing("x_edge.unresolved")
        .or_else(|| database.missing("x_edge.indirect"));
    let mut stmt =
        db.prepare("SELECT kind, text, ref FROM x_evidence WHERE entry = ?1 ORDER BY kind, ref")?;
    page.evidence = stmt
        .query_map([entry], |row| {
            Ok(Evidence {
                kind: row.get(0)?,
                text: row.get(1)?,
                reference: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // the path of the first parameter it reads, else of the first it responds to
    let parameter = page
        .reads
        .first()
        .map(|read| &read.parameter)
        .or_else(|| page.responds.first().map(|response| &response.parameter));
    if let Some(parameter) = parameter.cloned() {
        let facts = facts(database, db, &parameter.id)?;
        page.path = Some(ParameterPath::through(entry, parameter, facts));
    }
    Ok(Some(page))
}

fn facts(database: &ReleaseDatabase, db: &Connection, id: &str) -> rusqlite::Result<Facts> {
    Ok(Facts {
        readers: readers(db, id)?
            .into_iter()
            .map(|entry| database.function_ref(entry))
            .collect::<rusqlite::Result<_>>()?,
        derivers: responders(database, db, id, How::Derives)?,
        signal: responders(database, db, id, How::Signal)?,
    })
}

fn count(db: &Connection, sql: &str, entry: i64) -> rusqlite::Result<i64> {
    db.query_row(sql, [entry], |row| row.get(0))
}

pub(super) fn reads(db: &Connection, entry: i64) -> rusqlite::Result<Vec<Read>> {
    let mut stmt = db.prepare_cached(
        "SELECT p.id, p.page, p.name, p.scope, r.how FROM x_reads r \
         JOIN x_parameter p ON p.id = r.parameter_id WHERE r.entry = ?1 ORDER BY p.page, p.name",
    )?;
    let rows = stmt.query_map([entry], |row| {
        Ok(Read {
            parameter: ParameterRef::from_row(row)?,
            how: row.get(4)?,
        })
    })?;
    rows.collect()
}

fn links(
    database: &ReleaseDatabase,
    db: &Connection,
    sql: &str,
    entry: i64,
) -> rusqlite::Result<Links> {
    let mut stmt = db.prepare(sql)?;
    let all = stmt
        .query_map([entry], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(i64, i64)>>>()?;
    let more = all.len().saturating_sub(LINKS);
    let functions = all
        .into_iter()
        .take(LINKS)
        .map(|(entry, sites)| {
            Ok(Link {
                function: database.function_ref(entry)?,
                sites,
            })
        })
        .collect::<rusqlite::Result<_>>()?;
    Ok(Links { functions, more })
}

fn outside(db: &Connection, entry: i64) -> rusqlite::Result<Vec<Outside>> {
    let mut stmt = db.prepare(
        "SELECT DISTINCT to_addr, kind IN ('jump', 'indirect_jump') FROM x_edge \
         WHERE from_entry = ?1 AND to_entry IS NULL AND to_addr IS NOT NULL ORDER BY to_addr",
    )?;
    let rows = stmt.query_map([entry], |row| {
        Ok(Outside {
            address: row.get(0)?,
            jump: row.get(1)?,
        })
    })?;
    rows.collect()
}
