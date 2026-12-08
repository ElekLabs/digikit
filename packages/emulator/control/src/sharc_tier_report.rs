//! The answer of `sharc.tier_report`: the fast tier's per-root report as plain JSON.
//!
//! The names are the engine's own (`fast::tier_report`); the profile adapter in packages/sharc-rig-kit maps them to annotation
//! series. Nothing here knows a profile format.

use serde_json::{Value, json};
use sharc_peer::{RootState, TierReport};

/// `None` is a DSP without a fast tier.
pub fn tier_report_json(report: Option<&TierReport>) -> Value {
    let Some(report) = report else {
        return json!({"fast": false, "cov": false, "roots": []});
    };
    let roots: Vec<Value> = report
        .roots
        .iter()
        .map(|r| {
            let (state, reason) = match &r.state {
                RootState::Built => ("built", None),
                RootState::Refused(why) => ("refused", Some(why.as_str())),
                RootState::Untried => ("untried", None),
            };
            let declined: serde_json::Map<String, Value> = r
                .declined
                .iter()
                .map(|d| (d.kind.to_string(), d.count.into()))
                .collect();
            json!({
                "pc": r.pc,
                "state": state,
                "reason": reason,
                "calls": r.calls,
                "insns": r.insns,
                "declined": declined,
                "decline_reasons": r.decline_reasons,
                "exits": r.exits.iter().map(|e| json!({
                    "pc": e.pc, "kind": e.kind, "count": e.count,
                    "insns": e.insns, "gap_insns": e.gap_insns,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({"fast": true, "cov": report.cov, "roots": roots})
}

#[cfg(test)]
mod tests;
