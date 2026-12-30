//! Which results come first.

use std::{cmp::Ordering, collections::BTreeMap};

use super::row::Row;
use crate::measure::FLOOR_DB;

fn rank(row: &Row) -> (bool, bool, f64) {
    (row.unjudged().is_none(), row.likely(), row.severity())
}

fn worse(a: &Row, b: &Row) -> Ordering {
    rank(b).partial_cmp(&rank(a)).unwrap_or(Ordering::Equal)
}

/// The worst row of every (module, knob, motion), worst first.
pub(crate) fn grouped<'a>(rows: impl Iterator<Item = &'a Row>) -> Vec<&'a Row> {
    let mut worst: BTreeMap<(&str, &str, super::Motion), &Row> = BTreeMap::new();
    for row in rows {
        let key = (row.module.as_str(), row.knob.as_str(), row.kind);
        let better = worst
            .get(&key)
            .is_none_or(|held| (rank(row), row.change_db) > (rank(held), held.change_db));
        if better {
            worst.insert(key, row);
        }
    }
    let mut out: Vec<&Row> = worst.into_values().collect();
    out.sort_by(|a, b| worse(a, b));
    out
}

/// The rows to show with picture and sound: the worst likely fault of each knob, at most `most`.
pub(crate) fn examples(rows: &[Row], most: usize) -> Vec<&Row> {
    let mut sorted: Vec<&Row> = rows
        .iter()
        .filter(|r| r.likely() && r.severity() > FLOOR_DB)
        .collect();
    sorted.sort_by(|a, b| worse(a, b));
    let mut out: Vec<&Row> = Vec::new();
    for row in sorted {
        if out.len() < most
            && !out
                .iter()
                .any(|o| o.knob == row.knob && o.module == row.module)
        {
            out.push(row);
        }
    }
    out
}
