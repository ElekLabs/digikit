//! The parameters that a query leaves. They come page by page, the pages and the parameters of one page
//! in the order of the database's parameter table. With a text, those it names come first.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params_from_iter};

use super::terms::Terms;
use crate::symbols::index::{ParameterRef, release_database::ReleaseDatabase};

/// Each parameter once, from the first database that has it.
pub(super) fn narrowed<'a>(
    databases: impl Iterator<Item = &'a ReleaseDatabase>,
    terms: Option<&Terms>,
) -> rusqlite::Result<Vec<ParameterRef>> {
    let mut seen = HashSet::new();
    let mut pages: HashMap<String, usize> = HashMap::new();
    let mut found = Vec::new();
    for db in databases.filter_map(ReleaseDatabase::ready) {
        let matched = terms.map(|terms| matched(db, terms)).transpose()?;
        let mut stmt = db.prepare("SELECT id, page, name, scope FROM x_parameter")?;
        for parameter in stmt.query_map([], ParameterRef::from_row)? {
            let parameter = parameter?;
            let best = match &matched {
                None => 0,
                Some(matched) => match matched.get(&parameter.id) {
                    Some(best) => *best,
                    None => continue,
                },
            };
            if seen.insert(parameter.id.clone()) {
                let next = pages.len();
                let page = *pages.entry(parameter.page.clone()).or_insert(next);
                found.push(((best, page), parameter));
            }
        }
    }
    found.sort_by_key(|(order, _)| *order);
    Ok(found.into_iter().map(|(_, parameter)| parameter).collect())
}

/// The ids that the text finds, each with its `best`.
fn matched(db: &Connection, terms: &Terms) -> rusqlite::Result<HashMap<String, i64>> {
    let mut values = Vec::new();
    let sql = terms.select("x_search.id", "= 'parameter'", &mut values);
    let mut stmt = db.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(values), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    rows.collect()
}
