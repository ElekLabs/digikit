//! One rule of a conformance case, as a report holds it: `ok` is true when the rule held on every block, false when a
//! block broke it and null when it was not judged. `message` says why it broke or was not judged.

use serde_json::{Value, json};

/// The rule that a case gives the same output whatever the memory held that the device does not clear.
pub(crate) const ANY_START: &str = "same from any start";
/// The seed of the words that such a case plays over.
pub(crate) const START_SEED: u64 = 0x5eed_1234;
/// The blocks that the effect chain counted before each start of such a case. On a device a load, or off and on, almost
/// never comes at block 0, and `dk_fx_in.block` only counts up: an effect cannot use it to see a start. The TypeScript
/// cases (`packages/sharc-rig-kit/src/cases.ts`) have the same count.
pub(crate) const BLOCKS_BEFORE: u32 = 100_000;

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

    /// The any-start rule. `difference`: where two plays differ. `passed`: no play broke another rule.
    pub(crate) fn of_starts(difference: Option<&'a str>, passed: bool) -> Self {
        match difference {
            Some(why) => Self::Broke(why),
            None if passed => Self::Held,
            None => Self::NotJudged(
                "Not judged: a rule broke in a play, so not every output was compared.".into(),
            ),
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
