use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::{
    FirmwareIndex, FunctionRef, ParameterRef, Processor, gap,
    pair::Pair,
    parameter_path::{Facts, ParameterPath},
    release_database::ReleaseDatabase,
    response::{Response, responses},
    sql_error,
};

/// The most callers or callees a page lists; the rest is counted.
const LINKS: usize = 40;

/// The instructions of one call, or why they are not known.
#[derive(Debug, Serialize)]
pub(crate) struct Cost {
    pub(crate) insns: Option<i64>,
    pub(crate) note: Option<String>,
}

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
    pub(crate) role: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) insns: Option<i64>,
    /// The instructions of one call in its own code, as estimated without running it.
    /// None where this processor's code has no estimate at all.
    pub(crate) cost: Option<Cost>,
    pub(crate) path: Option<ParameterPath>,
    /// None where no load of this processor is ever recorded.
    pub(crate) reads: Option<Vec<Read>>,
    pub(crate) reads_note: Option<String>,
    /// The parameters it was seen to respond to: those it works state out from first.
    /// None where no run records a function of this processor.
    pub(crate) responds: Option<Vec<Response>>,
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
    /// None when the database has no function at `entry`. `via` is the parameter the person came from.
    pub(crate) fn function(
        &self,
        cpu: Processor,
        entry: i64,
        via: Option<&str>,
    ) -> Result<Option<Function>, String> {
        let database = self.database(cpu);
        let db = database.db()?;
        page(database, db, entry, via).map_err(sql_error)
    }
}

fn page(
    database: &ReleaseDatabase,
    db: &Connection,
    entry: i64,
    via: Option<&str>,
) -> rusqlite::Result<Option<Function>> {
    let sql = format!(
        "SELECT {}, f.role, f.text, f.insns, f.cost, f.pair_release, f.pair_entry \
         FROM x_function f WHERE f.entry = ?1",
        FunctionRef::COLUMNS
    );
    let Some(mut page) = db
        .query_row(&sql, [entry], |row| {
            let release: Option<String> = row.get(10)?;
            let pair_entry: Option<i64> = row.get(11)?;
            Ok(Function {
                function: FunctionRef::from_row(database.cpu(), row)?,
                role: row.get(6)?,
                text: row.get(7)?,
                insns: row.get(8)?,
                cost: row.get::<_, Option<i64>>(9)?.map(|insns| Cost {
                    insns: Some(insns),
                    note: None,
                }),
                pair: release
                    .zip(pair_entry)
                    .map(|(release, entry)| Pair::of(release, entry)),
                path: None,
                reads: None,
                reads_note: None,
                responds: None,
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
        })
        .optional()?
    else {
        return Ok(None);
    };
    let records = gap::records_runs_and_loads(database.cpu());
    if page.cost.is_none() && records {
        page.cost = Some(Cost {
            insns: None,
            note: Some(gap::cost(database)),
        });
    }
    if page.pair.is_none() {
        page.pair_note = gap::pair(database);
    }
    let reads = reads(db, entry)?;
    if reads.is_empty() && records {
        page.reads_note = gap::reads(database);
    }
    page.reads = (records || !reads.is_empty()).then_some(reads);
    let responds = responses(db, entry)?;
    if responds.is_empty() && records {
        page.responds_note = gap::responds(database);
    }
    page.responds = (records || !responds.is_empty()).then_some(responds);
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
    page.calls_note = gap::calls(database);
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
    let related = page
        .reads
        .iter()
        .flatten()
        .map(|read| &read.parameter)
        .chain(
            page.responds
                .iter()
                .flatten()
                .map(|response| &response.parameter),
        );
    if let Some(parameter) = ParameterPath::choose(via, related).cloned() {
        let facts = Facts::of(database, db, &parameter.id)?;
        page.path = ParameterPath::through(Some(entry), parameter, facts);
    }
    Ok(Some(page))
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
