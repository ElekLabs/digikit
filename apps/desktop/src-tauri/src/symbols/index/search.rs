use std::collections::HashSet;

use rusqlite::{Connection, Row, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};

use super::{
    Database, FirmwareIndex, FunctionRef, ParameterRef, Processor, source::Source, sql_error,
};

/// The trigram index finds a part of a word from this many characters on; a shorter term is compared.
const MIN_TERM: usize = 3;
const MAX_LIMIT: usize = 200;
/// One function has several rows (its name, its strings): fetch more so that the limit counts functions.
const ROWS_PER_FUNCTION: usize = 4;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Query {
    pub(crate) text: String,
    /// Both processors when there is none.
    pub(crate) cpu: Option<Processor>,
    #[serde(default)]
    pub(crate) named_only: bool,
    /// The most results of each group.
    pub(crate) limit: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct Hit {
    #[serde(flatten)]
    pub(crate) function: FunctionRef,
    /// The string of the function that was found, when it was not the function itself.
    pub(crate) string: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Group {
    pub(crate) hits: Vec<Hit>,
    /// There are more results than the limit allows.
    pub(crate) more: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Results {
    pub(crate) parameters: Vec<ParameterRef>,
    pub(crate) dsp: Group,
    pub(crate) main: Group,
    pub(crate) databases: Vec<Database>,
}

impl FirmwareIndex {
    pub(crate) fn search(&self, query: &Query) -> Result<Results, String> {
        let mut results = Results {
            parameters: Vec::new(),
            dsp: Group::default(),
            main: Group::default(),
            databases: self.databases(),
        };
        let terms: Vec<&str> = query.text.split_whitespace().collect();
        let limit = query.limit.clamp(1, MAX_LIMIT);
        if terms.is_empty() {
            return Ok(results);
        }
        let mut seen = HashSet::new();
        for source in [&self.sharc, &self.coldfire] {
            if query.cpu.is_some_and(|cpu| cpu != source.cpu()) {
                continue;
            }
            let Some(db) = source.ready() else { continue };
            for parameter in parameters(db, &terms, limit).map_err(sql_error)? {
                if results.parameters.len() < limit && seen.insert(parameter.id.clone()) {
                    results.parameters.push(parameter);
                }
            }
            let group =
                functions(source, db, &terms, query.named_only, limit).map_err(sql_error)?;
            match source.cpu() {
                Processor::Sharc => results.dsp = group,
                Processor::Coldfire => results.main = group,
            }
        }
        Ok(results)
    }
}

/// The WHERE and ORDER BY parts that the views define for what a person typed
/// (`reader_views.search_query`), with exact and prefix hits of the title before the others.
struct Terms {
    filter: String,
    order: String,
    filter_values: Vec<Value>,
    order_values: Vec<Value>,
}

impl Terms {
    fn new(terms: &[&str]) -> Self {
        let mut filter = Vec::new();
        let mut values = Vec::new();
        let indexed: Vec<String> = terms
            .iter()
            .filter(|t| t.chars().count() >= MIN_TERM)
            .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
            .collect();
        if !indexed.is_empty() {
            filter.push("x_search MATCH ?".to_string());
            values.push(Value::Text(indexed.join(" ")));
        }
        for term in terms.iter().filter(|t| t.chars().count() < MIN_TERM) {
            filter.push(
                "(x_search.title LIKE ? ESCAPE '!' OR x_search.body LIKE ? ESCAPE '!')".into(),
            );
            let like = Value::Text(format!("%{}%", escape(term)));
            values.extend([like.clone(), like]);
        }
        let typed = terms.join(" ");
        let rest = if indexed.is_empty() {
            "length(x_search.title), x_search.title"
        } else {
            "x_search.rank"
        };
        Self {
            filter: filter.join(" AND "),
            order: format!(
                "CASE WHEN x_search.title LIKE ? ESCAPE '!' THEN 0 \
                 WHEN x_search.title LIKE ? ESCAPE '!' THEN 1 ELSE 2 END, x_search.kind, {rest}, \
                 x_search.entry, x_search.id"
            ),
            filter_values: values,
            order_values: vec![
                Value::Text(escape(&typed)),
                Value::Text(format!("{}%", escape(&typed))),
            ],
        }
    }

    fn values(&self, limit: usize) -> impl Iterator<Item = Value> {
        self.filter_values
            .iter()
            .chain(&self.order_values)
            .cloned()
            .chain([Value::Integer(limit as i64)])
    }
}

fn escape(term: &str) -> String {
    term.replace('!', "!!")
        .replace('%', "!%")
        .replace('_', "!_")
}

fn parameters(
    db: &Connection,
    terms: &[&str],
    limit: usize,
) -> rusqlite::Result<Vec<ParameterRef>> {
    let terms = Terms::new(terms);
    let sql = format!(
        "SELECT p.id, p.page, p.name, p.scope FROM x_search \
         JOIN x_parameter p ON p.id = x_search.id \
         WHERE x_search.kind = 'parameter' AND {} ORDER BY {} LIMIT ?",
        terms.filter, terms.order
    );
    let mut stmt = db.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(terms.values(limit)), parameter_ref)?;
    rows.collect()
}

pub(super) fn parameter_ref(row: &Row<'_>) -> rusqlite::Result<ParameterRef> {
    Ok(ParameterRef {
        id: row.get(0)?,
        page: row.get(1)?,
        name: row.get(2)?,
        scope: row.get(3)?,
    })
}

/// `0x1c24e9`, `1c24e9` or `FUN_1c24e9`.
fn address(terms: &[&str]) -> Option<i64> {
    let [term] = terms else { return None };
    let term = term.to_ascii_lowercase();
    let digits = term
        .strip_prefix("0x")
        .or_else(|| term.strip_prefix("fun_"))
        .unwrap_or(&term);
    i64::from_str_radix(digits, 16).ok()
}

fn functions(
    source: &Source,
    db: &Connection,
    terms: &[&str],
    named_only: bool,
    limit: usize,
) -> rusqlite::Result<Group> {
    let named = if named_only {
        "AND f.name IS NOT NULL AND f.name_source IS NOT 'rule'"
    } else {
        ""
    };
    let mut hits = Vec::new();
    let mut seen = HashSet::new();
    if let Some(entry) = address(terms) {
        let exists: bool = db.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM x_function f WHERE f.entry = ?1 {named})"),
            [entry],
            |row| row.get(0),
        )?;
        if exists {
            seen.insert(entry);
            hits.push(Hit {
                function: source.function_ref(entry)?,
                string: None,
            });
        }
    }
    let terms = Terms::new(terms);
    let sql = format!(
        "SELECT f.entry, f.name, f.name_source, \
         CASE WHEN x_search.kind = 'string' THEN x_search.title END FROM x_search \
         JOIN x_function f ON f.entry = x_search.entry \
         WHERE x_search.kind <> 'parameter' AND {} {named} ORDER BY {} LIMIT ?",
        terms.filter, terms.order
    );
    let fetch = limit * ROWS_PER_FUNCTION + 1;
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params_from_iter(terms.values(fetch)))?;
    let (mut read, mut more) = (0, false);
    while let Some(row) = rows.next()? {
        read += 1;
        let entry: i64 = row.get(0)?;
        if !seen.insert(entry) {
            continue;
        }
        if hits.len() == limit {
            more = true;
            break;
        }
        hits.push(Hit {
            function: FunctionRef {
                cpu: source.cpu(),
                entry,
                name: row.get(1)?,
                name_source: row.get(2)?,
            },
            string: row.get(3)?,
        });
    }
    Ok(Group {
        hits,
        more: more || read == fetch,
    })
}
