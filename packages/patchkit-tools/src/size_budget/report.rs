//! The text of the findings: what grew, by which symbols, and what to do about it.

use super::baseline::{Finding, PATH, limit_for};
use std::fmt::Write;

pub fn num(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

const DO: &str = "Make it smaller, move it one layer out (flashed, package, module or service),\n  or raise the limit in this PR with a reason";

/// The text of one finding; `symbols` is the heading and the table of an item over its limit.
pub fn finding(f: &Finding, symbols: Option<(String, Vec<(String, i64)>)>) -> String {
    let mut o = String::new();
    match f {
        Finding::Over { item, limit, now } => {
            let _ = writeln!(
                o,
                "size budget: {item} is over its limit: {} B, limit {} (+{})",
                num(*now),
                num(*limit),
                num(now - limit)
            );
            if let Some((heading, rows)) = symbols {
                let _ = writeln!(o, "  {heading}:");
                for (name, n) in rows {
                    let _ = writeln!(o, "    {:>9}  {name}", num(n));
                }
            }
            let _ = writeln!(
                o,
                "  {DO}: \"limit\" {} and a new \"reason\" for {item} in {PATH}.",
                limit_for(*now)
            );
        }
        Finding::NoLimit { item, now } => {
            let _ = writeln!(
                o,
                "size budget: {item} ({} B) has no limit: add \"limit\" {} and a \"reason\" for it in {PATH}.",
                num(*now),
                limit_for(*now)
            );
        }
        Finding::Slack { item, limit, now } => {
            let _ = writeln!(
                o,
                "size budget: {item} lies far under its limit ({} B, limit {}): lower it with `mise run size:budget -- --write`.",
                num(*now),
                num(*limit)
            );
        }
        Finding::Gone { item } => {
            let _ = writeln!(
                o,
                "size budget: {item} is gone: remove it with `mise run size:budget -- --write`."
            );
        }
    }
    o
}
