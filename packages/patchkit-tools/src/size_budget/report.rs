//! The text of the findings: what grew, by which symbols, and what to do about it.

use super::baseline::{Finding, PATH};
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

const DO: &str = "Make it smaller, move it one layer out (flashed, package, module or service),\n  or raise the number in this PR with a reason line";

/// The text of one finding; `symbols` is the heading and the table of an item that grew.
pub fn finding(f: &Finding, symbols: Option<(String, Vec<(String, i64)>)>) -> String {
    let mut o = String::new();
    match f {
        Finding::Grew { item, max, now } => {
            let _ = writeln!(
                o,
                "size budget: {item} grew: {} -> {} B (+{})",
                num(*max),
                num(*now),
                num(now - max)
            );
            if let Some((heading, rows)) = symbols {
                let _ = writeln!(o, "  {heading}:");
                for (name, n) in rows {
                    let _ = writeln!(o, "    {:>9}  {name}", num(n));
                }
            }
            let _ = writeln!(o, "  {DO}: \"max\" and \"reason\" of {item} in {PATH}.");
        }
        Finding::NoLimit { item, now } => {
            let _ = writeln!(
                o,
                "size budget: {item} ({} B) has no number in {PATH}: add \"max\" and \"reason\" for it.",
                num(*now)
            );
        }
        Finding::Shrank { item, max, now } => {
            let _ = writeln!(
                o,
                "size budget: {item} shrank: {} -> {} B ({}): lower its number with `mise run size:budget -- --write`.",
                num(*max),
                num(*now),
                num(now - max)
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
