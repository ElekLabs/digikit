//! The checks of a play: what each measures on the output, and the evidence of it. A take of a target is measured by
//! the same code.

mod pitch;
mod tone;
mod voice;

#[cfg(test)]
mod tests;

use super::{Trace, input::read_f32};
use crate::measure::{peak, rms};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Check {
    kind: CheckKind,
    blocks: Option<[i64; 2]>,
    #[serde(default)]
    channel: Channel,
    min: Option<f64>,
    max: Option<f64>,
    limit: Option<f64>,
    freq: Option<f64>,
    amp: Option<f64>,
    tol: Option<f64>,
    file: Option<String>,
    atol: Option<f64>,
    gain: Option<f64>,
    rel_peak: Option<f64>,
    skip_blocks: Option<i64>,
    image_freq: Option<f64>,
    image_db_min: Option<f64>,
    windows: Option<usize>,
    window_blocks: Option<usize>,
    amp_spread: Option<f64>,
    phase_drift: Option<f64>,
    index: Option<usize>,
    equals: Option<u32>,
    of: Option<String>,
    other: Option<[i64; 2]>,
    after: Option<usize>,
    within: Option<usize>,
    expect: Option<f64>,
    note: Option<f64>,
    cents: Option<f64>,
    skip_periods: Option<f64>,
    is: Option<voice::Playhead>,
    slot: Option<u32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum CheckKind {
    Finite,
    Peak,
    NoClip,
    Level,
    MatchesTable,
    ScalesInput,
    SameAs,
    SameChannels,
    Differs,
    Repeats,
    Instructions,
    Tone,
    ToneStable,
    ToneFit,
    PitchHz,
    VoiceEnds,
    Cursor,
    Playhead,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Channel {
    #[default]
    Left,
    Right,
    Both,
}

/// The channels of `check` that names none: every channel that the play reads, `right` of them both.
pub(super) fn on_channels(check: &Value, right: bool) -> Vec<Value> {
    let kind = check["kind"].as_str().unwrap_or_default();
    let of_one = matches!(
        kind,
        "instructions" | "same-channels" | "same-as" | "voice-ends" | "cursor" | "playhead"
    );
    let channel = check["channel"].as_str();
    if of_one || !right || matches!(channel, Some("left" | "right")) {
        return vec![check.clone()];
    }
    let on = |channel: &str| {
        let mut check = check.clone();
        check["channel"] = json!(channel);
        check
    };
    // a level is of all samples at once, everything else is measured on each channel by itself
    if matches!(
        kind,
        "peak" | "finite" | "no-clip" | "matches-table" | "scales-input"
    ) {
        vec![on("both")]
    } else {
        vec![on("left"), on("right")]
    }
}

pub(super) fn check_result(
    case: &str,
    device: &str,
    kind: &str,
    failure: Option<String>,
    observed: Value,
    expected: Value,
) -> Value {
    json!({
        "case": case,
        "device": device,
        "kind": kind,
        "ok": failure.is_none(),
        "message": failure.unwrap_or_default(),
        "observed": observed,
        "expected": expected,
    })
}

/// What a check is of: the play, and where its files are.
pub(super) struct Heard<'a> {
    pub(super) case: &'a str,
    pub(super) module: &'a str,
    pub(super) device: &'a str,
    pub(super) trace: &'a Trace,
    pub(super) dir: &'a Path,
}

impl Check {
    pub(super) fn name(&self) -> &'static str {
        match self.kind {
            CheckKind::Finite => "finite",
            CheckKind::Peak => "peak",
            CheckKind::NoClip => "no-clip",
            CheckKind::Level => "level",
            CheckKind::MatchesTable => "matches-table",
            CheckKind::ScalesInput => "scales-input",
            CheckKind::SameAs => "same-as",
            CheckKind::SameChannels => "same-channels",
            CheckKind::Differs => "differs",
            CheckKind::Repeats => "repeats",
            CheckKind::Instructions => "instructions",
            CheckKind::Tone => "tone",
            CheckKind::ToneStable => "tone-stable",
            CheckKind::ToneFit => "tone-fit",
            CheckKind::PitchHz => "pitch-hz",
            CheckKind::VoiceEnds => "voice-ends",
            CheckKind::Cursor => "cursor",
            CheckKind::Playhead => "playhead",
        }
    }

    /// The blocks that the check looks at, as indices into `length` blocks.
    fn window(length: usize, range: Option<[i64; 2]>) -> std::ops::Range<usize> {
        let [first, end] = range
            .map(|pair| pair.map(|i| slice_index(i, length)))
            .unwrap_or([0, length]);
        first..end.max(first)
    }

    fn samples<'a>(
        &self,
        samples: &'a [[f32; 64]],
        range: Option<[i64; 2]>,
    ) -> impl Iterator<Item = f32> + 'a {
        let channel = match self.channel {
            Channel::Left => 0..32,
            Channel::Right => 32..64,
            Channel::Both => 0..64,
        };
        samples[Self::window(samples.len(), range)]
            .iter()
            .flat_map(move |block| block[channel.clone()].iter().copied())
    }

    /// The samples that the pin of this check is of.
    pub(super) fn pinned(&self, trace: &Trace) -> Option<Vec<f32>> {
        matches!(self.kind, CheckKind::SameAs)
            .then(|| self.samples(&trace.output, self.blocks).collect())
    }

    pub(super) fn evaluate(&self, heard: &Heard<'_>, mut expected: Value) -> Value {
        expected
            .as_object_mut()
            .expect("the decoded check is a table")
            .remove("kind");
        let mut observed = json!({});
        let evaluation = if matches!(self.kind, CheckKind::SameAs) {
            let samples = self
                .samples(&heard.trace.output, self.blocks)
                .collect::<Vec<_>>();
            crate::fingerprint::evaluate(
                &crate::fingerprint::pin_file(heard.dir, heard.module, heard.device, heard.case),
                &samples,
                &mut expected,
                &mut observed,
            )
        } else {
            self.measure(heard.trace, heard.dir, &mut observed, &mut expected)
        };
        check_result(
            heard.case,
            heard.device,
            self.name(),
            evaluation.unwrap_or_else(Some),
            observed,
            expected,
        )
    }

    fn measure(
        &self,
        trace: &Trace,
        fixture_dir: &Path,
        observed: &mut Value,
        expected: &mut Value,
    ) -> Result<Option<String>, String> {
        Ok(match self.kind {
            CheckKind::Finite => {
                expected["finite"] = json!(true);
                let first = self
                    .samples(&trace.output, self.blocks)
                    .enumerate()
                    .find(|(_, sample)| !sample.is_finite());
                *observed = match first {
                    Some((index, value)) => {
                        json!({"finite": false, "firstNonFinite": index, "value": value.to_string()})
                    }
                    None => json!({"finite": true}),
                };
                first.map(|_| "a sample is not finite".into())
            }
            CheckKind::Peak | CheckKind::NoClip => {
                let peak = self
                    .samples(&trace.output, self.blocks)
                    .map(f64::from)
                    .fold(0.0_f64, |top, sample| {
                        if top.is_nan() || sample.is_nan() {
                            f64::NAN
                        } else {
                            top.max(sample.abs())
                        }
                    });
                *observed = json!({ "peak": peak });
                if matches!(self.kind, CheckKind::NoClip) {
                    let limit = self.limit.unwrap_or(1.0);
                    expected["limit"] = json!(limit);
                    (peak > limit).then(|| format!("peak {peak} clips at {limit}"))
                } else if let Some(min) = self.min.filter(|&min| peak < min) {
                    Some(format!("peak {peak} is below {min}"))
                } else {
                    self.max
                        .filter(|&max| peak > max)
                        .map(|max| format!("peak {peak} is above {max}"))
                }
            }
            CheckKind::MatchesTable => {
                let file = self.file.as_deref().ok_or("the check needs a table file")?;
                let want = read_f32(fixture_dir, file)?;
                let got: Vec<_> = self.samples(&trace.output, self.blocks).collect();
                *observed = json!({ "samples": got.len() });
                expected["samples"] = json!(want.len());
                if got.len() != want.len() {
                    return Ok(Some(format!(
                        "the table has {} samples, the run {}",
                        want.len(),
                        got.len()
                    )));
                }
                let difference = got
                    .iter()
                    .zip(want)
                    .fold(0.0_f64, |top, (&actual, reference)| {
                        let delta = (f64::from(actual) - f64::from(reference)).abs();
                        if top.is_nan() || delta.is_nan() {
                            f64::NAN
                        } else {
                            top.max(delta)
                        }
                    });
                observed["maxAbsDiff"] = json!(difference);
                let atol = number(self.atol, "atol")?;
                if difference <= atol {
                    None
                } else {
                    Some(format!(
                        "the largest difference to {file} is {difference} (limit {atol})"
                    ))
                }
            }
            CheckKind::ScalesInput => {
                let gain = number(self.gain, "gain")?;
                let relative = self.rel_peak.unwrap_or(2_f64.powi(-20));
                let reference = self
                    .samples(&trace.input, self.blocks)
                    .map(|x| f64::from(x) * gain);
                let measured = self.samples(&trace.output, self.blocks);
                let (difference, peak) = measured.zip(reference).fold(
                    (0.0_f64, 0.0_f64),
                    |(error, peak), (value, reference)| {
                        (
                            error.max((f64::from(value) - reference).abs()),
                            peak.max(reference.abs()),
                        )
                    },
                );
                let bound = relative * peak;
                observed["referencePeak"] = json!(peak);
                observed["maxAbsDiff"] = json!(difference);
                expected["rel_peak"] = json!(relative);
                expected["maxAbsDiff"] = json!(bound);
                (difference > bound).then(|| format!("the output is not the input times {gain}: error {difference} is above {bound}"))
            }
            CheckKind::SameAs => unreachable!("a pin is evaluated above"),
            CheckKind::Instructions => {
                let of = self.of.as_deref().unwrap_or("steady");
                let instructions = &trace.instructions;
                let blocks = match of {
                    "first" => &instructions[..instructions.len().min(1)],
                    "idle" => &instructions[instructions.len().saturating_sub(1)..],
                    _ => &instructions[instructions.len().min(1)..],
                };
                let worst_block = blocks.iter().max();
                *observed = json!({ "worstBlock": worst_block, "blocks": blocks.len() });
                expected["of"] = json!(of);
                let max = number(self.max, "max")?;
                match worst_block {
                    None => Some(format!("the run has no {of} block")),
                    Some(&worst) => (worst as f64 > max)
                        .then(|| format!("{worst} instructions in a block ({of}), limit {max}")),
                }
            }
            CheckKind::SameChannels => {
                let n = trace.output.len();
                let [first, end] = self
                    .blocks
                    .map(|pair| pair.map(|i| slice_index(i, n)))
                    .unwrap_or([0, n]);
                let difference = trace.output[first..end.max(first)]
                    .iter()
                    .flat_map(|block| block[..32].iter().zip(&block[32..]))
                    .fold(0.0_f32, |top, (l, r)| top.max((l - r).abs()));
                *observed = json!({ "maxAbsDiff": difference });
                (difference != 0.0)
                    .then(|| format!("the two channels differ by up to {difference}"))
            }
            CheckKind::Tone => self.tone(trace, observed)?,
            CheckKind::ToneStable => self.tone_stable(trace, observed, expected)?,
            CheckKind::ToneFit => self.tone_fit(trace, observed)?,
            CheckKind::Level => {
                let samples: Vec<_> = self.samples(&trace.output, self.blocks).collect();
                let (peak, rms) = (peak(&samples), rms(&samples));
                *observed = json!({ "peak": peak, "rms": rms });
                let want = number(self.amp, "amp")?;
                let tol = number(self.tol, "tol")?;
                [("peak", peak), ("RMS", rms)]
                    .into_iter()
                    .find(|&(_, got)| (got - want).abs() > tol || got.is_nan())
                    .map(|(name, got)| {
                        format!("the {name} level is {got}, wanted {want} (tolerance {tol})")
                    })
            }
            CheckKind::Differs | CheckKind::Repeats => {
                let a = self.samples(&trace.output, self.blocks).map(f32::to_bits);
                let b = self.samples(&trace.output, self.other).map(f32::to_bits);
                let equal = a.eq(b);
                let wanted = matches!(self.kind, CheckKind::Repeats);
                *observed = json!({ "equal": equal });
                expected["equal"] = json!(wanted);
                (equal != wanted).then(|| {
                    format!(
                        "the two block ranges are {}",
                        if equal { "equal" } else { "not equal" }
                    )
                })
            }
            CheckKind::PitchHz => self.pitch(trace, observed, expected)?,
            CheckKind::VoiceEnds => self.voice_ends(trace, observed, expected)?,
            CheckKind::Cursor => self.cursor(trace, observed)?,
            CheckKind::Playhead => self.playhead(trace, observed)?,
        })
    }
}

fn number(value: Option<f64>, key: &str) -> Result<f64, String> {
    value.ok_or_else(|| format!("the check needs a number \"{key}\""))
}

fn slice_index(index: i64, length: usize) -> usize {
    if index < 0 {
        length.saturating_sub(index.unsigned_abs() as usize)
    } else {
        (index as usize).min(length)
    }
}

/// One check on one signal (one channel, blocks of 32 samples; a partial last block is dropped), such as a take of a
/// target. The result is as that of a check of a play.
pub(crate) fn evaluate_signal_check(spec: Value, signal: &[f32]) -> Result<Value, String> {
    let check: Check = serde_json::from_value(spec.clone()).map_err(|err| err.to_string())?;
    let trace = Trace {
        output: signal
            .as_chunks::<32>()
            .0
            .iter()
            .map(|chunk| {
                let mut block = [0.0; 64];
                block[..32].copy_from_slice(chunk);
                block
            })
            .collect(),
        ..Trace::default()
    };
    let heard = Heard {
        case: "",
        module: "",
        device: "",
        trace: &trace,
        dir: Path::new(""),
    };
    Ok(check.evaluate(&heard, spec))
}
