//! The first table: module by check.

use std::fmt::Write;

use super::module_run::ModuleRun;
use crate::{
    health::{Check, Reading},
    motion::Row,
};

/// The worst value of a knob check and whether it is a likely fault; `None` when no knob was judged.
fn knobs(rows: &[Row], check: Check) -> Option<(String, bool)> {
    let judged: Vec<&Row> = rows.iter().filter(|r| r.measured().is_some()).collect();
    if judged.is_empty() {
        return None;
    }
    let value = |row: &Row| {
        let f = row.measured()?;
        match check {
            Check::Click => row.click().then_some(f.click.moving_db),
            Check::Zipper => row.zipper().then_some(f.zipper.moving_db),
            // the sign turns the deepest into the largest
            _ => row.dropout().then_some(-f.dip_db),
        }
    };
    let worst = judged.iter().filter_map(|r| value(r)).reduce(f64::max);
    Some(match worst {
        Some(db) if check == Check::Dropout => (format!("{:.0} dB", -db), true),
        Some(db) => (format!("{db:.0} dB"), true),
        None => ("none".into(), false),
    })
}

fn readings(all: &[Reading], check: Check) -> Option<(String, bool)> {
    all.iter()
        .filter(|r| r.check == check)
        .max_by(|a, b| {
            (a.likely, a.rank)
                .partial_cmp(&(b.likely, b.rank))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|r| {
            let max = if r.on.contains("all knobs max") {
                " (max)"
            } else {
                ""
            };
            (format!("{}{max}", r.value), r.likely)
        })
}

pub(super) fn overview(runs: &[ModuleRun]) -> String {
    let mut out = String::from("<div class=\"wide\"><table><tr><th>Check</th>");
    for run in runs {
        let _ = write!(out, "<th>{}</th>", run.id);
    }
    out.push_str("</tr>");
    for check in Check::ALL {
        let _ = write!(out, "<tr><th>{}</th>", check.name());
        for run in runs {
            let cell = match check {
                Check::Click | Check::Zipper | Check::Dropout => knobs(&run.rows, check),
                _ => readings(&run.readings, check),
            };
            match cell {
                Some((value, true)) => {
                    let _ = write!(out, "<td class=\"f\">! {value}</td>");
                }
                Some((value, false)) => {
                    let _ = write!(out, "<td>{value}</td>");
                }
                None => out.push_str("<td class=\"n\">-</td>"),
            }
        }
        out.push_str("</tr>");
    }
    out.push_str("</table></div>");
    out
}
