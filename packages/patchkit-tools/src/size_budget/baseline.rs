//! `config/size-budget.json`: the largest size each item may have, with the reason for its last raise. It goes down with `--write`; it
//! goes up only by hand, with a new dated reason that the reviewer sees.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const PATH: &str = "config/size-budget.json";

const COMMENT: &str = "The size budget: bytes each item may have (patchkit-tools size-budget; docs/ENGINEERING.md \"Size budget\"). Lower a number with `mise run size:budget -- --write`. Raise one by hand: the new \"max\" and a new \"reason\", \"YYYY-MM-DD: one sentence\".";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Limit {
    pub max: i64,
    pub reason: String,
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Baseline(pub(super) BTreeMap<String, Limit>);

/// What a size says against its limit.
#[derive(PartialEq, Eq, Debug)]
pub enum Finding {
    Grew { item: String, max: i64, now: i64 },
    NoLimit { item: String, now: i64 },
    Shrank { item: String, max: i64, now: i64 },
    Gone { item: String },
}

impl Finding {
    pub fn fails(&self) -> bool {
        matches!(self, Finding::Grew { .. } | Finding::NoLimit { .. })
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
            let (Some(max), Some(reason)) = (v["max"].as_i64(), v["reason"].as_str()) else {
                return Err(format!("{PATH}: {key} needs \"max\" and \"reason\""));
            };
            out.insert(
                key.clone(),
                Limit {
                    max,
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
            .map(|(k, l)| (k.clone(), json!({"max": l.max, "reason": l.reason})))
            .collect();
        let v = json!({"_comment": COMMENT, "items": items});
        format!("{v:#}\n")
    }

    pub fn judge(&self, sizes: &BTreeMap<String, i64>) -> Vec<Finding> {
        let mut out = vec![];
        for (item, &now) in sizes {
            let item = item.clone();
            match self.0.get(&item).map(|l| l.max) {
                None => out.push(Finding::NoLimit { item, now }),
                Some(max) if now > max => out.push(Finding::Grew { item, max, now }),
                Some(max) if now < max => out.push(Finding::Shrank { item, max, now }),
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
            if l.max > old.max && l.reason == old.reason {
                out.push(format!(
                    "{item}: \"max\" was raised from {} to {} without a new \"reason\"",
                    old.max, l.max
                ));
            }
        }
        out
    }

    /// Lower every limit to the size now and drop the items that are gone. Nothing rises and nothing is added.
    pub fn shrink(&mut self, sizes: &BTreeMap<String, i64>) {
        self.0.retain(|k, _| sizes.contains_key(k));
        for (k, l) in &mut self.0 {
            l.max = l.max.min(sizes[k]);
        }
    }
}

#[cfg(test)]
mod tests;
