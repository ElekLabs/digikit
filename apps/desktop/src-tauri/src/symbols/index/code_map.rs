//! The code of one processor as a map: its functions, which of them belong together, and who calls whom.

mod class_name;
mod grouping;

use rusqlite::Connection;
use serde::Serialize;

use super::{FirmwareIndex, ParameterRef, Processor, sql_error};
use grouping::{Member, group};

#[cfg(test)]
mod tests;

/// A function as the map names it.
#[derive(Debug, Serialize)]
pub(crate) struct MapFunction {
    pub(crate) entry: i64,
    /// In bytes.
    pub(crate) size: i64,
    pub(crate) name: Option<String>,
    pub(crate) label: Option<String>,
    pub(crate) mark: Option<String>,
    #[serde(skip)]
    name_source: Option<String>,
}

/// Functions that belong together.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Block {
    pub(crate) name: String,
    /// Indexes into the map's functions, in the order of their addresses.
    pub(crate) functions: Vec<usize>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CodeMap {
    pub(crate) cpu: Processor,
    pub(crate) functions: Vec<MapFunction>,
    pub(crate) blocks: Vec<Block>,
    /// Caller and callee, as indexes into the functions; each pair once.
    pub(crate) calls: Vec<(usize, usize)>,
    /// The parameters that a recorded run saw a function of this processor respond to.
    pub(crate) measured: Vec<ParameterRef>,
}

impl FirmwareIndex {
    pub(crate) fn code_map(&self, cpu: Processor) -> Result<CodeMap, String> {
        load(cpu, self.database(cpu).db()?).map_err(sql_error)
    }
}

fn load(cpu: Processor, db: &Connection) -> rusqlite::Result<CodeMap> {
    let functions = functions(db)?;
    let calls = calls(db, &functions)?;
    let members: Vec<Member<'_>> = functions
        .iter()
        .map(|function| Member {
            entry: function.entry,
            name: function.name.as_deref(),
            name_source: function.name_source.as_deref(),
            sure: function.mark.as_deref() == Some("sure"),
        })
        .collect();
    let blocks = group(&members, &calls);
    Ok(CodeMap {
        cpu,
        blocks,
        calls,
        measured: measured(db)?,
        functions,
    })
}

/// In the order of their addresses.
fn functions(db: &Connection) -> rusqlite::Result<Vec<MapFunction>> {
    let mut stmt = db.prepare(
        "SELECT entry, size, name, label, mark, name_source FROM x_function ORDER BY entry",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(MapFunction {
            entry: row.get(0)?,
            size: row.get::<_, Option<i64>>(1)?.unwrap_or(0),
            name: row.get(2)?,
            label: row.get(3)?,
            mark: row.get(4)?,
            name_source: row.get(5)?,
        })
    })?;
    rows.collect()
}

fn calls(db: &Connection, functions: &[MapFunction]) -> rusqlite::Result<Vec<(usize, usize)>> {
    let index = |entry: i64| functions.binary_search_by_key(&entry, |f| f.entry).ok();
    let mut stmt = db.prepare(
        "SELECT DISTINCT from_entry, to_entry FROM x_edge \
         WHERE from_entry IS NOT NULL AND to_entry IS NOT NULL AND from_entry <> to_entry \
         ORDER BY from_entry, to_entry",
    )?;
    let mut rows = stmt.query([])?;
    let mut calls = Vec::new();
    while let Some(row) = rows.next()? {
        if let (Some(from), Some(to)) = (index(row.get(0)?), index(row.get(1)?)) {
            calls.push((from, to));
        }
    }
    Ok(calls)
}

fn measured(db: &Connection) -> rusqlite::Result<Vec<ParameterRef>> {
    let mut stmt = db.prepare(
        "SELECT id, page, name, scope FROM x_parameter \
         WHERE id IN (SELECT parameter_id FROM x_responds WHERE entry IS NOT NULL) ORDER BY page, name, id",
    )?;
    let rows = stmt.query_map([], ParameterRef::from_row)?;
    rows.collect()
}
