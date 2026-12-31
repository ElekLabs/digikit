//! The checks of a play judged: those that the play can show pass or fail, the others are not judged. The rig and a
//! recording are judged here alike.

#[cfg(test)]
mod tests;

use serde_json::Value;

use super::check::{Check, Heard};
use crate::result::Status;

/// What a play tells besides its sound.
pub(super) struct Shows {
    /// The instructions and the words of the voice.
    pub(super) words: bool,
    /// That the voice ended.
    pub(super) end: bool,
    pub(super) right: bool,
    /// Why a check is not judged, as the start of its note.
    pub(super) why_not: &'static str,
}

impl Shows {
    fn judges(&self, check: &Value) -> bool {
        match check["kind"].as_str() {
            Some("instructions" | "cursor" | "playhead") => self.words,
            Some("voice-ends") => self.end,
            _ => self.right || check["channel"] != "right",
        }
    }
}

/// What the checks of a play found.
#[derive(Default)]
pub(crate) struct Judged {
    pub(super) failures: Vec<String>,
    /// The checks that need what the play does not show.
    pub(super) unjudged: Vec<String>,
    pub(super) passed: usize,
    why_not: &'static str,
}

impl Judged {
    /// Judge `checks`; a table may differ by `tolerance` more than its check says.
    pub(super) fn of(
        heard: &Heard<'_>,
        checks: Vec<Value>,
        shows: &Shows,
        tolerance: f64,
    ) -> Result<Self, String> {
        let mut judged = Self {
            failures: heard.trace.implicit_failure.iter().cloned().collect(),
            why_not: shows.why_not,
            ..Self::default()
        };
        for mut expected in checks {
            if !shows.judges(&expected) {
                let kind = expected["kind"].as_str().unwrap_or_default();
                judged.unjudged.push(kind.to_owned());
                continue;
            }
            if let Some(atol) = expected["atol"].as_f64() {
                expected["atol"] = atol.max(tolerance).into();
            }
            let check: Check =
                serde_json::from_value(expected.clone()).map_err(|err| err.to_string())?;
            let result = check.evaluate(heard, expected);
            if result["ok"] == false {
                judged
                    .failures
                    .push(format!("{}: {}", result["kind"], result["message"]).replace('"', ""));
            } else {
                judged.passed += 1;
            }
        }
        Ok(judged)
    }

    /// The status of the case and the notes under it.
    pub(crate) fn result(self) -> (Status, Vec<String>) {
        let status = if !self.failures.is_empty() {
            Status::Fail
        } else if self.passed == 0 {
            Status::NotRun
        } else {
            Status::Pass
        };
        let mut notes = self.failures;
        if !self.unjudged.is_empty() {
            notes.push(format!("{}: {}.", self.why_not, self.unjudged.join(", ")));
        }
        (status, notes)
    }
}
