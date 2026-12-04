//! The optional annotation series of a producer that tracked what a native tier did per root (`emu.sharc.tier`, `emu.sharc.tier.exit`;
//! fields in docs/INSTRUMENTATION.md "Annotation series"). A profile without them gives no rows; nothing else reads them.

use crate::profile::{Annotation, Profile};
use serde::Serialize;

pub const TIER_SERIES: &str = "emu.sharc.tier";
pub const EXIT_SERIES: &str = "emu.sharc.tier.exit";

/// One line per root: where it stands, its calls and instructions, and the exit that left it most often.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct TierRow {
    pub root: u64,
    pub tier: String,
    pub calls: u64,
    pub insns: u64,
    /// `pc:kind xcount`, when the root has exit rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_exit: Option<String>,
}

pub fn rows(p: &Profile) -> Vec<TierRow> {
    let exits: Vec<&Annotation> = p
        .annotations
        .iter()
        .filter(|a| a.series == EXIT_SERIES)
        .collect();
    p.annotations
        .iter()
        .filter(|a| a.series == TIER_SERIES)
        .map(|a| {
            let top = exits
                .iter()
                .filter(|e| e.num("root") == Some(a.addr as f64))
                .max_by(|x, y| {
                    let (cx, cy) = (x.num("count").unwrap_or(0.0), y.num("count").unwrap_or(0.0));
                    cx.total_cmp(&cy).then(y.addr.cmp(&x.addr))
                });
            TierRow {
                root: a.addr,
                tier: a.str("tier").unwrap_or("?").into(),
                calls: a.num("calls").unwrap_or(0.0) as u64,
                insns: a.num("insns").unwrap_or(0.0) as u64,
                top_exit: top.map(|e| {
                    format!(
                        "{:#x}:{} x{}",
                        e.addr,
                        e.str("kind").unwrap_or("?"),
                        e.num("count").unwrap_or(0.0) as u64
                    )
                }),
            }
        })
        .collect()
}

pub fn lines(rows: &[TierRow]) -> String {
    let mut s = String::new();
    if rows.is_empty() {
        return s;
    }
    s.push_str("tier by root (emu.sharc.tier):\n");
    for r in rows {
        s.push_str(&format!(
            "  {:#08x} {:<8} calls {:>8} insns {:>12}{}\n",
            r.root,
            r.tier,
            r.calls,
            r.insns,
            r.top_exit
                .as_ref()
                .map_or(String::new(), |e| format!("  top exit {e}"))
        ));
    }
    s
}

#[cfg(test)]
mod tests;
