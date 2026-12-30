//! One rule of a conformance case, as a report holds it: `ok` is true when the rule held on every block, false when a
//! block broke it and null when it was not judged. `message` says why it broke or was not judged.

use serde_json::{Value, json};

pub(crate) enum Finding<'a> {
    Held,
    Broke(&'a str),
    NotJudged(String),
}

impl<'a> Finding<'a> {
    /// A rule that `judged` of the `blocks` of a case were held to: a play stops at the first block that breaks a rule.
    pub(crate) fn of_blocks(failure: Option<&'a str>, judged: usize, blocks: usize) -> Self {
        match failure {
            Some(why) => Self::Broke(why),
            None if judged < blocks => Self::NotJudged(format!(
                "Not judged: a play stopped where another rule broke, after {judged} of {blocks} blocks."
            )),
            None => Self::Held,
        }
    }

    pub(crate) fn entry(
        self,
        case: &str,
        device: &str,
        kind: &str,
        observed: Value,
        expected: Value,
    ) -> Value {
        let (ok, message) = match self {
            Self::Held => (Some(true), String::new()),
            Self::Broke(why) => (Some(false), why.into()),
            Self::NotJudged(why) => (None, why),
        };
        json!({
            "case": case,
            "device": device,
            "kind": kind,
            "ok": ok,
            "message": message,
            "observed": observed,
            "expected": expected,
        })
    }
}
