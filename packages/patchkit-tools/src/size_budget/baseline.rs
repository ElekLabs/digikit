//! `config/size-budget.json`: the limit of each item, with the reason for its last raise. A limit holds room above the size, so a change
//! inside it touches nothing. It goes down with `--write`; it goes up only by hand, with a new dated reason that the reviewer sees.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const PATH: &str = "config/size-budget.json";

const COMMENT: &str = "The size budget: the limit of each item in bytes, not its size (patchkit-tools size-budget; docs/ENGINEERING.md \"Size budget\"). Raise one by hand: the new \"limit\" and a new \"reason\", \"YYYY-MM-DD: one sentence\". Lower the slack ones with `mise run size:budget -- --write`.";

/// The step a limit is rounded to: 1 KiB, or 256 B for an item under 16 KiB.
fn step(size: i64) -> i64 {
    if size < 16 * 1024 { 256 } else { 1024 }
}

/// The limit for an item of `size`: the size rounded up to the next step, plus one step.
pub fn limit_for(size: i64) -> i64 {
    let step = step(size);
    ((size + step - 1) / step + 1) * step
}

/// Whether a limit lies more than three steps above its item.
fn slack(limit: i64, size: i64) -> bool {
    limit - size > 3 * step(size)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Limit {
    pub bytes: i64,
    pub reason: String,
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Baseline(pub(super) BTreeMap<String, Limit>);

/// What a size says against its limit.
#[derive(PartialEq, Eq, Debug)]
pub enum Finding {
    Over { item: String, limit: i64, now: i64 },
    NoLimit { item: String, now: i64 },
    Slack { item: String, limit: i64, now: i64 },
    Gone { item: String },
}

impl Finding {
    pub fn fails(&self) -> bool {
        matches!(self, Finding::Over { .. } | Finding::NoLimit { .. })
    }
}

/// `YYYY-MM-DD: ` and some text.
fn dated(reason: &str) -> bool {
    let b = reason.as_bytes();
    b.len() > 12
        && b[..10].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
        && &b[10..12] == b": "
}

impl Baseline {
    pub fn parse(text: &str) -> Result<Baseline, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("{PATH}: {e}"))?;
        let items = v["items"]
            .as_object()
            .ok_or_else(|| format!("{PATH}: no \"items\" object"))?;
        let mut out = BTreeMap::new();
        for (key, v) in items {
            let (Some(bytes), Some(reason)) = (v["limit"].as_i64(), v["reason"].as_str()) else {
                return Err(format!("{PATH}: {key} needs \"limit\" and \"reason\""));
            };
            out.insert(
                key.clone(),
                Limit {
                    bytes,
                    reason: reason.into(),
                },
            );
        }
        Ok(Baseline(out))
    }

    pub fn to_text(&self) -> String {
        let items: Map<String, Value> = self
            .0
            .iter()
            .map(|(k, l)| (k.clone(), json!({"limit": l.bytes, "reason": l.reason})))
            .collect();
        let v = json!({"_comment": COMMENT, "items": items});
        format!("{v:#}\n")
    }

    pub fn judge(&self, sizes: &BTreeMap<String, i64>) -> Vec<Finding> {
        let mut out = vec![];
        for (item, &now) in sizes {
            let item = item.clone();
            match self.0.get(&item).map(|l| l.bytes) {
                None => out.push(Finding::NoLimit { item, now }),
                Some(limit) if now > limit => out.push(Finding::Over { item, limit, now }),
                Some(limit) if slack(limit, now) => {
                    out.push(Finding::Slack { item, limit, now });
                }
                Some(_) => {}
            }
        }
        out.extend(
            self.0
                .keys()
                .filter(|k| !sizes.contains_key(*k))
                .map(|k| Finding::Gone { item: k.clone() }),
        );
        out
    }

    /// The limits that lack a reason: every reason is dated, and a limit above the one of `before` (the merge base), or one that is new
    /// there, has a reason of its own.
    pub fn unexplained(&self, before: Option<&Baseline>) -> Vec<String> {
        let mut out = vec![];
        for (item, l) in &self.0 {
            if !dated(&l.reason) {
                out.push(format!(
                    "{item}: \"reason\" must read \"YYYY-MM-DD: one sentence\""
                ));
                continue;
            }
            let Some(old) = before.and_then(|b| b.0.get(item)) else {
                continue;
            };
            if l.bytes > old.bytes && l.reason == old.reason {
                out.push(format!(
                    "{item}: \"limit\" was raised from {} to {} without a new \"reason\"",
                    old.bytes, l.bytes
                ));
            }
        }
        out
    }

    /// Lower the slack limits and drop the items that are gone. Nothing rises and nothing is added.
    pub fn lower(&mut self, sizes: &BTreeMap<String, i64>) {
        self.0.retain(|k, _| sizes.contains_key(k));
        for (k, l) in &mut self.0 {
            if slack(l.bytes, sizes[k]) {
                l.bytes = limit_for(sizes[k]);
            }
        }
    }

    pub fn limit(&self, item: &str) -> Option<i64> {
        self.0.get(item).map(|l| l.bytes)
    }
}

#[cfg(test)]
mod tests;
