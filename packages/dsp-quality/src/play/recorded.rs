//! A play that something else than the rig rendered: a host voice, a recording of a target. Its `capture.json` names the
//! case and holds what the recorder saw besides the sound; the case's checks judge it as they judge a play of the rig.

use std::{fs, path::Path};

use dksample::{WavLimits, read_wav};
use serde::Deserialize;

use super::{
    Trace,
    check::{Check, Heard, on_channels},
};
use crate::plan::PlayCase;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recorded {
    pub(crate) module: String,
    pub(crate) device: String,
    pub(crate) case: String,
    /// A WAV file beside the manifest at 48 kHz, from the first block of the first note.
    wav: String,
    /// The difference to a table that the recorder's arithmetic alone can make.
    #[serde(default)]
    tolerance: f64,
    /// The block in which the voice said that it ended; absent when the recorder cannot tell, `null` when it did not end.
    #[serde(default, deserialize_with = "told")]
    ends: Option<Option<usize>>,
}

/// A field that is there, also as `null`.
fn told<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Option<usize>>, D::Error> {
    Option::<usize>::deserialize(from).map(Some)
}

/// What the checks of a recorded play found.
pub(crate) struct Judged {
    pub(crate) failures: Vec<String>,
    /// The checks that need what the recorder did not record.
    pub(crate) unjudged: Vec<String>,
    pub(crate) passed: usize,
}

impl Recorded {
    /// The manifest in `dir`; `None` when it is not one of a play.
    pub(crate) fn read(dir: &Path) -> Result<Option<Self>, String> {
        let path = dir.join("capture.json");
        let text = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: serde_json::Value =
            serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if value.get("case").is_none() {
            return Ok(None);
        }
        serde_json::from_value(value)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    fn trace(&self, dir: &Path) -> Result<(Trace, bool), String> {
        let path = dir.join(&self.wav);
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (rate, channels) = read_wav(&bytes, &WavLimits::default())
            .map_err(|e| format!("{}: {e:?}", path.display()))?;
        if rate != 48_000 || channels.is_empty() {
            return Err(format!("{}: no sound at 48000 Hz", path.display()));
        }
        let right = channels.len() > 1;
        let blocks = channels[0].len() / 32;
        let mut trace = Trace::default();
        for block in 0..blocks {
            trace.output.push(std::array::from_fn(|i| {
                let channel = channels.get(i / 32);
                channel.map_or(0.0, |samples| samples[block * 32 + i % 32] as f32)
            }));
            let ended = self.ends.flatten().is_some_and(|at| block >= at);
            trace.active.push(u32::from(!ended));
        }
        if trace.output.iter().flatten().any(|x| !x.is_finite()) {
            trace.implicit_failure = Some("a sample is not finite".into());
        }
        Ok((trace, right))
    }

    /// Judge the recording in `dir` by the checks of `case`, whose files are in `tables`.
    pub(crate) fn judge(
        &self,
        dir: &Path,
        case: &PlayCase,
        tables: &Path,
    ) -> Result<Judged, String> {
        let (trace, right) = self.trace(dir)?;
        let heard = Heard {
            case: &case.name,
            module: &self.module,
            device: &self.device,
            trace: &trace,
            dir: tables,
        };
        let mut judged = Judged {
            failures: trace.implicit_failure.iter().cloned().collect(),
            unjudged: Vec::new(),
            passed: 0,
        };
        for mut expected in case.checks.iter().flat_map(|c| on_channels(c, right)) {
            let kind = expected["kind"].as_str().unwrap_or_default().to_owned();
            let unseen = matches!(kind.as_str(), "instructions" | "cursor" | "playhead")
                || (kind == "voice-ends" && self.ends.is_none())
                || (expected["channel"] == "right" && !right);
            if unseen {
                judged.unjudged.push(kind);
                continue;
            }
            if let Some(atol) = expected["atol"].as_f64() {
                expected["atol"] = atol.max(self.tolerance).into();
            }
            let check: Check =
                serde_json::from_value(expected.clone()).map_err(|err| err.to_string())?;
            let result = check.evaluate(&heard, expected);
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
}

#[cfg(test)]
mod tests;
