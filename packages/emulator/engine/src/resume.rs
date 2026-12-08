//! What a load says about resuming: whether the card names a checkpoint, whether the load restored a saved pair and of which kind,
//! and when it did not, why.
//!
//! A checkpoint entry holds a marker (`checkpoint.json`: the token, the MAIN and the core it was saved on). A ready pair has none.
//! The card's `resume.key` names a checkpoint only while the entry for the card exists: a load that boots cold drops the token first,
//! so the pair it publishes is the ready pair of the card and never an entry under a token key (which a later load would take for
//! the checkpoint).

#![cfg_attr(not(feature = "sharc"), allow(dead_code))]

use std::path::Path;

mod import;
pub use import::{ImportPair, pair_token};

use serde_json::{Value, json};

use crate::cards::RESUME_KEY;

/// The token a card names its checkpoint by (`resume.key` next to the image), when it has one.
pub fn resume_token(card: &Path) -> Option<String> {
    let text = std::fs::read_to_string(card.with_file_name(RESUME_KEY)).ok()?;
    let token = text.trim();
    (!token.is_empty()).then(|| token.to_string())
}

/// The marker file of a checkpoint entry.
pub const MARKER: &str = "checkpoint.json";
const SNAPSHOT: &str = "digi-audio-m5.snap";

/// The marker bytes of a checkpoint of `token` saved on `main` and `core`.
pub fn marker_bytes(token: &str, main: &str, core: &str) -> Vec<u8> {
    json!({"token": token, "main": main, "core": core})
        .to_string()
        .into_bytes()
}

fn read_marker(entry: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(entry.join(MARKER)).ok()?).ok()
}

/// Why a token has no entry under this load's key: its entry is gone (evicted), or it exists under another key (the card, the
/// firmware or the core changed since).
fn why_missed(root: &Path, token: &str, main: &str, core: &str) -> &'static str {
    let Ok(entries) = std::fs::read_dir(root) else {
        return "evicted";
    };
    let saved = entries
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| read_marker(&e.path()))
        .find(|m| m["token"] == token);
    match saved {
        None => "evicted",
        Some(m) if m["main"] != main => "firmware",
        Some(m) if m["core"] != core => "core",
        Some(_) => "card",
    }
}

/// The key to look the load's pair up under, and the report of it.
pub struct ResumeLoad {
    pub stem: String,
    /// The load restores the pair stored under `stem`.
    pub hit: bool,
    pub report: Value,
}

/// Decide a load's pair key and what it says about resuming. `key` computes the pair key from the card as it is now.
///
/// A card that names a checkpoint and has no usable one (no entry under the key, or `start` is `cold`, or the pair was found
/// unusable: `unusable`) is booting cold, so its token is dropped and the key is computed again: the cold boot publishes the card's
/// ready pair. With `start: snapshot` nothing boots, so the token stays.
pub fn plan_resume(
    root: &Path,
    card: Option<&Path>,
    start: &str,
    unusable: bool,
    (main, core): (&str, &str),
    import: Option<&ImportPair>,
    key: impl Fn() -> Result<String, String>,
) -> Result<ResumeLoad, String> {
    // An offered pair goes into the store first (it writes the card's token), then the load goes on as a normal checkpoint hit.
    // A refusal boots cold with its reason.
    let admitted = import
        .filter(|_| start != "cold")
        .map(|pair| pair.admit(root, card, (main, core), &key));
    let refused = admitted.and_then(Result::err);
    // a refused pair boots cold: the card's older token must not resume an older pair
    if let (Some(_), Some(card)) = (refused, card) {
        let _ = std::fs::remove_file(card.with_file_name(RESUME_KEY));
    }
    let token = card.and_then(resume_token);
    // a key with the card's token holds its checkpoint or nothing: another pair there is no checkpoint, and is not restored
    let restores = |stem: &str| {
        let entry = root.join(stem);
        start != "cold"
            && refused.is_none()
            && entry.join(SNAPSHOT).is_file()
            && token
                .as_ref()
                .is_none_or(|t| read_marker(&entry).is_some_and(|m| m["token"] == *t))
    };
    let mut stem = key()?;
    let mut hit = restores(&stem);
    let mut reason = None;
    if let (Some(token), Some(card)) = (&token, card)
        && !hit
        && start != "snapshot"
    {
        reason = Some(if unusable {
            "unusable"
        } else if start == "cold" {
            "cold"
        } else {
            why_missed(root, token, main, core)
        });
        let _ = std::fs::remove_file(card.with_file_name(RESUME_KEY));
        stem = key()?;
        // the new key has no token: the card's ready pair, which a cold boot publishes
        hit = restores(&stem);
    }
    let kind = hit.then_some(if reason.is_none() && token.is_some() {
        "checkpoint"
    } else {
        "ready"
    });
    let reason = refused.or(reason).or_else(|| match (hit, &token) {
        (false, None) if start == "cold" => Some("cold"),
        (false, None) => Some("no-token"),
        _ => None,
    });
    Ok(ResumeLoad {
        stem,
        hit,
        report: json!({
            "hit": hit, "kind": kind, "token": token, "reason": reason,
            "imported": admitted.is_some_and(|a| a.is_ok()),
            "main": main, "core": core,
        }),
    })
}

#[cfg(test)]
mod tests;
