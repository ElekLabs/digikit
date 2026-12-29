//! The first table: module by check.

use std::fmt::Write;

use super::module_run::ModuleRun;
use crate::{
    health::{Check, Reading},
    motion::{Row, Verdict},
};

/// The worst value of a knob check and whether it is a likely fault; `None` when it could judge no row.
fn knobs(rows: &[Row], check: Check) -> Option<(String, bool)> {
    let verdicts: Vec<Verdict> = rows
        .iter()
        .map(|row| match check {
            Check::Click => row.click_verdict(),
            Check::Zipper => row.zipper_verdict(),
            _ => row.dropout_verdict(),
        })
        .filter(|&verdict| verdict != Verdict::Unjudged)
        .collect();
    let faults = verdicts.iter().filter_map(|&verdict| match verdict {
        Verdict::Fault(db) => Some(db),
        _ => None,
    });
    // a dropout is the worse the lower it is
    let worst = if check == Check::Dropout {
        faults.reduce(f64::min)
    } else {
        faults.reduce(f64::max)
    };
    match worst {
        Some(db) => Some((format!("{db:.0} dB"), true)),
        None => (!verdicts.is_empty()).then(|| ("none".into(), false)),
    }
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

#[cfg(test)]
mod tests;
