//! The functions of one processor that a query leaves, in the order of the list: with a text, those whose
//! name it finds first (terms.rs); then the named ones by where the name comes from and by name, then
//! the rest by address.

use rusqlite::{Connection, params_from_iter, types::Value};

use super::{
    Row,
    terms::Terms,
    window::{self, Part},
};
use crate::symbols::index::{FunctionRef, release_database::ReleaseDatabase};

/// The order of the named functions: by where the name comes from, then by name.
const BY_NAME: &str = "CASE f.name_source WHEN 'declared' THEN 0 WHEN 'finding' THEN 1 \
     WHEN 'observed' THEN 2 WHEN 'carried' THEN 3 WHEN 'symbol' THEN 4 ELSE 5 END, f.name COLLATE NOCASE, f.entry";

pub(super) struct Functions<'a> {
    database: &'a ReleaseDatabase,
    /// The `WITH` clause and the join that keep the functions a text finds; empty without a text.
    with: String,
    join: &'static str,
    values: Vec<Value>,
    named_only: bool,
}

impl<'a> Functions<'a> {
    pub(super) fn new(
        database: &'a ReleaseDatabase,
        terms: Option<&Terms>,
        named_only: bool,
    ) -> Self {
        let mut values = Vec::new();
        let (with, join) = match terms {
            None => (String::new(), ""),
            Some(terms) => {
                let mut found = terms.select(
                    "x_search.entry, x_search.kind, x_search.title",
                    "<> 'parameter'",
                    &mut values,
                );
                if let Some(address) = terms.address() {
                    found.push_str(" UNION ALL SELECT ?, 'function', NULL, 0");
                    values.push(Value::Integer(address));
                }
                // the string shows only when nothing else matched
                let with = format!(
                    "WITH hit AS (SELECT entry, min(best) AS best, \
                     CASE WHEN min(best) = 5 \
                     THEN min(CASE WHEN kind = 'string' THEN title END) END AS string \
                     FROM ({found}) GROUP BY entry) "
                );
                (with, "JOIN hit ON hit.entry = f.entry")
            }
        };
        Self {
            database,
            with,
            join,
            values,
            named_only,
        }
    }

    /// The rows that are left, and of them those that `keep` holds for.
    fn from(&self, keep: &str) -> String {
        let conditions: Vec<&str> = [self.named_only.then_some("f.name IS NOT NULL"), Some(keep)]
            .into_iter()
            .flatten()
            .filter(|condition| !condition.is_empty())
            .collect();
        let filter = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };
        format!("FROM x_function f {} {filter}", self.join)
    }

    fn db(&self) -> Option<&Connection> {
        self.database.ready()
    }

    pub(super) fn count(&self) -> rusqlite::Result<usize> {
        self.count_where("")
    }

    fn count_where(&self, keep: &str) -> rusqlite::Result<usize> {
        let Some(db) = self.db() else { return Ok(0) };
        let sql = format!("{}SELECT count(*) {}", self.with, self.from(keep));
        db.query_row(&sql, params_from_iter(&self.values), |row| {
            row.get::<_, i64>(0)
        })
        .map(|count| count as usize)
    }

    /// The entries of all the rows that are left.
    pub(super) fn entries(&self) -> rusqlite::Result<Vec<i64>> {
        let Some(db) = self.db() else {
            return Ok(Vec::new());
        };
        let sql = format!(
            "{}SELECT f.entry {} ORDER BY f.entry",
            self.with,
            self.from("")
        );
        let mut stmt = db.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(&self.values), |row| row.get(0))?;
        rows.collect()
    }

    pub(super) fn rows(&self, part: Part) -> rusqlite::Result<Vec<Row>> {
        if !self.join.is_empty() {
            let order = format!("hit.best, f.name IS NULL, {BY_NAME}");
            return self.select("", &order, part);
        }
        // Without a text the list is the named functions and then the rest by address: the index
        // on the entry gives the second part without a sort of the whole table.
        let named = self.count_where("f.name IS NOT NULL")?;
        let [first, rest] = window::parts([named, usize::MAX], part.skip, part.take);
        let mut rows = Vec::new();
        if first.take > 0 {
            rows = self.select("f.name IS NOT NULL", BY_NAME, first)?;
        }
        if rest.take > 0 && !self.named_only {
            rows.extend(self.select("f.name IS NULL", "f.entry", rest)?);
        }
        Ok(rows)
    }

    fn select(&self, keep: &str, order: &str, part: Part) -> rusqlite::Result<Vec<Row>> {
        let Some(db) = self.db() else {
            return Ok(Vec::new());
        };
        let string = match self.join {
            "" => "NULL",
            _ => "hit.string",
        };
        // the sort carries the keys only; the columns are read for the rows of the page
        let sql = format!(
            "{}SELECT {}, {string} FROM x_function f {} WHERE f.entry IN \
             (SELECT f.entry {} ORDER BY {order} LIMIT ? OFFSET ?) ORDER BY {order}",
            self.with,
            FunctionRef::COLUMNS,
            self.join,
            self.from(keep)
        );
        let window = [part.take, part.skip].map(|n| Value::Integer(n as i64));
        let cpu = self.database.cpu();
        let mut stmt = db.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(self.values.iter().chain(&window)), |row| {
            Ok(Row::Function {
                function: FunctionRef::from_row(cpu, row)?,
                string: row.get(6)?,
            })
        })?;
        rows.collect()
    }
}
