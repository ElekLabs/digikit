//! Expand the shared case matrix against a device's declared machine parameters.

use std::num::NonZeroUsize;

use serde::Deserialize;

use crate::{machine::spec::MachineSpec, py_random::PyRandom};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Matrix {
    limits: Limits,
    corners: Corners,
    modulation: Modulation,
    long: Long,
    retrigger: Retrigger,
    poly: Poly,
    sample: Sample,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    notes: Vec<u8>,
    settle: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Corners {
    notes: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Modulation {
    notes: Vec<u8>,
    blocks: NonZeroUsize,
    seed: u64,
    step: f64,
    square_note: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Long {
    note: u8,
    blocks: NonZeroUsize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Retrigger {
    note: u8,
    velocities: Vec<u8>,
    blocks: NonZeroUsize,
    interval: NonZeroUsize,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Poly {
    notes: Vec<[u8; 2]>,
    pub(super) blocks: NonZeroUsize,
    pub(super) second_voice_block: usize,
    pub(super) max_block: usize,
    pub(super) min_block: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    frames: u32,
    source_rate: u32,
    pitch: u32,
    play_fwd: u32,
    runs: Vec<SampleRun>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleRun {
    name: String,
    note: u8,
    blocks: NonZeroUsize,
    channels: Option<u32>,
    start: Option<u32>,
    end: Option<u32>,
    play: Option<u32>,
    pitch_bound: Option<PitchBound>,
    /// The loop start and fade of a looped note; the run is left out for a machine with no `loop` parameter.
    #[serde(rename = "loop")]
    loop_start: Option<u32>,
    xfd: Option<u32>,
    /// The note starts at the neutral pitch and takes the pitch word `bend_to` at block `bend_at`.
    bend_at: Option<usize>,
    bend_to: Option<u32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PitchBound {
    Min,
    Max,
}

pub(super) struct Case {
    pub(super) name: String,
    pub(super) group: &'static str,
    pub(super) blocks: usize,
    pub(super) kind: Kind,
    /// Play it again over other words in `.PKBSS`: the output must be the same.
    pub(super) any_start: bool,
}

pub(super) enum Kind {
    Voice(Voice),
    Poly { notes: [u8; 2], shape: Poly },
}

pub(super) struct Voice {
    pub(super) note: u8,
    pub(super) velocity: u8,
    pub(super) words: Words,
    pub(super) retrigger: Option<NonZeroUsize>,
    pub(super) sample: Option<SampleSetup>,
}

impl Voice {
    pub(super) fn triggered(&self, k: usize) -> bool {
        k == 0
            || self
                .retrigger
                .is_some_and(|interval| k % interval.get() == 0)
    }
}

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SampleSetup {
    pub(super) frames: u32,
    pub(super) source_rate: u32,
    pub(super) channels: u32,
}

pub(super) type Row = Vec<(String, u32)>;

pub(super) enum Words {
    Static(Row),
    /// The row, with `pitch` set to `to` from block `at` on.
    Bend { row: Row, at: usize, to: u32 },
    Walk { seed: u64, step: f64, sample: bool },
    Square,
}

impl Matrix {
    pub(super) fn cases(&self, spec: &MachineSpec) -> Result<Vec<Case>, String> {
        let short = self
            .limits
            .settle
            .checked_add(1)
            .ok_or("settle blocks overflow")?;
        let n = spec.params.len();
        let corners = 1_usize
            .checked_shl(n as u32)
            .ok_or("too many machine parameters")?;
        let defaults: Row = spec
            .params
            .iter()
            .map(|p| (p.id.clone(), p.default))
            .collect();
        let mut out = Vec::new();
        for &note in &self.limits.notes {
            out.push(voice(
                "limits",
                format!("all-default/note{note}"),
                note,
                short,
                Words::Static(defaults.clone()),
            ));
            for p in &spec.params {
                for (tag, word) in [("min", p.lo), ("max", p.hi), ("mid", p.mid())] {
                    if word != p.default {
                        out.push(voice(
                            "limits",
                            format!("{}={tag}/note{note}", p.id),
                            note,
                            short,
                            Words::Static(overrides(&defaults, &[(&p.id, word)])),
                        ));
                    }
                }
            }
        }
        for &note in &self.corners.notes {
            for bits in 0..corners {
                let mut tag = String::with_capacity(n.max(1));
                let row = spec
                    .params
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let high = bits & (1 << i) != 0;
                        tag.push(if high { 'H' } else { 'L' });
                        (p.id.clone(), if high { p.hi } else { p.lo })
                    })
                    .collect();
                if tag.is_empty() {
                    tag.push('-');
                }
                out.push(voice(
                    "corners",
                    format!("corner-{tag}/note{note}"),
                    note,
                    short,
                    Words::Static(row),
                ));
            }
        }
        for &note in &self.modulation.notes {
            out.push(self.walk("modulation", note, false));
        }
        let note = self.modulation.square_note;
        out.push(voice(
            "modulation",
            format!("square-every-block/note{note}"),
            note,
            self.modulation.blocks.get(),
            Words::Square,
        ));
        let note = self.long.note;
        out.push(voice(
            "long",
            format!("long-note/note{note}"),
            note,
            self.long.blocks.get(),
            Words::Static(defaults.clone()),
        ));
        out.extend(self.retriggers("retrigger", &defaults));
        if spec.fixtures.iter().any(|fixture| fixture == "sample-pool")
            && spec.sample_records.is_some()
        {
            self.sample_cases(spec, &defaults, &mut out);
        }
        // one case plays a second time over other words in .PKBSS, which the device does not clear: the one that plays
        // the sound
        let sound = if spec.fixtures.iter().any(|fixture| fixture == "sample-pool") {
            "sample"
        } else {
            "long"
        };
        if let Some(case) = out.iter_mut().find(|case| case.group == sound) {
            case.any_start = true;
        }
        for &notes in &self.poly.notes {
            out.push(Case {
                name: format!("two-voices/notes{},{}", notes[0], notes[1]),
                group: "writes",
                blocks: self.poly.blocks.get(),
                kind: Kind::Poly {
                    notes,
                    shape: self.poly.clone(),
                },
                any_start: false,
            });
        }
        Ok(out)
    }

    fn walk(&self, group: &'static str, note: u8, sample: bool) -> Case {
        voice(
            group,
            format!("random-walk/note{note}"),
            note,
            self.modulation.blocks.get(),
            Words::Walk {
                seed: self.modulation.seed + u64::from(note),
                step: self.modulation.step,
                sample,
            },
        )
    }

    fn retriggers(&self, group: &'static str, words: &Row) -> impl Iterator<Item = Case> + '_ {
        let words = words.clone();
        self.retrigger.velocities.iter().map(move |&velocity| {
            let interval = self.retrigger.interval;
            Case {
                name: format!("retrigger-every-{interval}/vel{velocity}"),
                group,
                blocks: self.retrigger.blocks.get(),
                any_start: false,
                kind: Kind::Voice(Voice {
                    note: self.retrigger.note,
                    velocity,
                    words: Words::Static(words.clone()),
                    retrigger: Some(interval),
                    sample: None,
                }),
            }
        })
    }

    fn sample_cases(&self, spec: &MachineSpec, defaults: &Row, out: &mut Vec<Case>) {
        let find = |id| spec.params.iter().find(|p| p.id == id);
        let (Some(_), Some(_), Some(end), Some(_), Some(pitch)) = (
            find("smp"),
            find("start"),
            find("end"),
            find("play"),
            find("pitch"),
        ) else {
            return;
        };
        let setup = |channels| SampleSetup {
            frames: self.sample.frames,
            source_rate: self.sample.source_rate,
            channels,
        };
        let with_sample = |mut case: Case, channels| {
            if let Kind::Voice(ref mut voice) = case.kind {
                voice.sample = Some(setup(channels));
            }
            case
        };
        let words = |start, end, play, pitch| {
            overrides(
                defaults,
                &[
                    ("smp", 0),
                    ("start", start),
                    ("end", end),
                    ("play", play),
                    ("pitch", pitch),
                ],
            )
        };
        for case in &self.sample.runs {
            if case.loop_start.is_some() && find("loop").is_none() {
                continue;
            }
            let pitch_word = match case.pitch_bound {
                Some(PitchBound::Min) => pitch.lo,
                Some(PitchBound::Max) => pitch.hi,
                None => self.sample.pitch,
            };
            let mut row = words(
                case.start.unwrap_or(0),
                case.end.unwrap_or(end.hi),
                case.play.unwrap_or(self.sample.play_fwd),
                pitch_word,
            );
            if let Some(start) = case.loop_start {
                row = overrides(&row, &[("loop", start), ("xfd", case.xfd.unwrap_or(0))]);
            }
            let words = match (case.bend_at, case.bend_to) {
                (Some(at), Some(to)) => Words::Bend { row, at, to },
                _ => Words::Static(row),
            };
            out.push(with_sample(
                voice(
                    "sample",
                    format!("{}/note{}", case.name, case.note),
                    case.note,
                    case.blocks.get(),
                    words,
                ),
                case.channels.unwrap_or(2),
            ));
        }
        let fwd = words(0, end.hi, self.sample.play_fwd, self.sample.pitch);
        out.extend(
            self.retriggers("sample", &fwd)
                .map(|case| with_sample(case, 2)),
        );
        out.extend(
            self.modulation
                .notes
                .iter()
                .map(|&note| with_sample(self.walk("sample", note, true), 2)),
        );
    }
}

fn voice(group: &'static str, name: String, note: u8, blocks: usize, words: Words) -> Case {
    Case {
        group,
        name,
        blocks,
        any_start: false,
        kind: Kind::Voice(Voice {
            note,
            velocity: 100,
            words,
            retrigger: None,
            sample: None,
        }),
    }
}

fn overrides(defaults: &Row, changes: &[(&str, u32)]) -> Row {
    let mut row = defaults.clone();
    for (id, word) in &mut row {
        if let Some((_, value)) = changes.iter().find(|(key, _)| *key == id.as_str()) {
            *word = *value;
        }
    }
    row
}

impl Words {
    pub(super) fn settings(&self) -> serde_json::Value {
        use serde_json::json;
        match self {
            Self::Static(row) => json!({"kind": "static", "words": row}),
            Self::Bend { row, at, to } => {
                json!({"kind": "bend", "words": row, "at": at, "to": to})
            }
            Self::Walk { seed, step, sample } => {
                json!({"kind": "random-walk", "seed": seed, "step": step, "samplePinned": sample})
            }
            Self::Square => json!({"kind": "square-every-block"}),
        }
    }

    pub(super) fn rows<'a>(&'a self, spec: &'a MachineSpec) -> impl FnMut(usize, &mut Row) + 'a {
        let mut positions: Vec<_> = spec.params.iter().map(|p| f64::from(p.default)).collect();
        let mut rng = match *self {
            Self::Walk { seed, .. } => Some(PyRandom::new(seed)),
            _ => None,
        };
        move |k, row| {
            row.clear();
            match *self {
                Self::Static(ref words) => row.extend_from_slice(words),
                Self::Bend {
                    row: ref words,
                    at,
                    to,
                } => {
                    row.extend_from_slice(words);
                    if k >= at {
                        *row = overrides(row, &[("pitch", to)]);
                    }
                }
                Self::Square => row.extend(
                    spec.params
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (p.id.clone(), if (i + k) % 2 == 0 { p.lo } else { p.hi })),
                ),
                Self::Walk { step, sample, .. } => {
                    if sample {
                        row.push(("smp".into(), 0));
                    }
                    for (p, position) in spec.params.iter().zip(&mut positions) {
                        if sample && p.id == "smp" {
                            continue;
                        }
                        let (lo, hi) = (f64::from(p.lo), f64::from(p.hi));
                        let mut x = *position
                            + (-step + (2.0 * step) * rng.as_mut().unwrap().random()) * (hi - lo);
                        if x < lo {
                            x = 2.0 * lo - x;
                        }
                        if x > hi {
                            x = 2.0 * hi - x;
                        }
                        *position = x.clamp(lo, hi);
                        row.push((p.id.clone(), *position as u32));
                    }
                }
            }
        }
    }
}
