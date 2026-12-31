//! What a view draws and plays for one failure, as data: envelopes and levels in bins over time, the failed stretches and
//! short excerpts of the sound.

mod player;

use std::ops::Range;

use serde::{Deserialize, Serialize};

pub(crate) use player::Player;

use super::expectation::Expectation;
use crate::{
    health::Evidence,
    measure::{peak, rms, without},
    motion::{Row, Take},
};

/// Points of a lane over the whole recording.
const BINS: usize = 600;
/// What a player holds of a take: 0.6 s around the worst place.
const EXCERPT: usize = 28_800;
/// The window of the zipper and dropout measures.
const WINDOW: usize = 960;
const RATE: f64 = 48_000.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Envelope {
    pub(crate) lo: Vec<f64>,
    pub(crate) hi: Vec<f64>,
}

/// The measured level over time, with its limit line.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Levels {
    pub(crate) label: String,
    /// Against the loudest resting signal.
    pub(crate) db: Vec<f64>,
    pub(crate) limit_db: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Plot {
    pub(crate) seconds: f64,
    /// The knob position, 0 to 1.
    pub(crate) knob: Option<Vec<f64>>,
    pub(crate) output: Envelope,
    pub(crate) levels: Option<Levels>,
    /// Failed stretches, in seconds.
    pub(crate) marks: Vec<[f64; 2]>,
    /// The stretch that the players hold.
    pub(crate) excerpt: [f64; 2],
    pub(crate) players: Vec<Player>,
}

fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn bins(length: usize) -> Vec<Range<usize>> {
    let size = length.div_ceil(BINS).max(1);
    (0..length)
        .step_by(size)
        .map(|from| from..(from + size).min(length))
        .collect()
}

fn envelope(x: &[f32]) -> Envelope {
    let (lo, hi) = bins(x.len())
        .into_iter()
        .map(|bin| {
            let (lo, hi) = x[bin]
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            (round(f64::from(lo)), round(f64::from(hi)))
        })
        .unzip();
    Envelope { lo, hi }
}

/// The part of `length` that the players hold, around `at`.
fn excerpt(length: usize, at: usize) -> Range<usize> {
    let from = at
        .saturating_sub(EXCERPT / 2)
        .min(length.saturating_sub(EXCERPT));
    from..(from + EXCERPT).min(length)
}

fn seconds(range: &Range<usize>) -> [f64; 2] {
    [
        round(range.start as f64 / RATE),
        round(range.end as f64 / RATE),
    ]
}

/// Ranges that touch, as one.
fn joined(ranges: impl IntoIterator<Item = Range<usize>>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match out.last_mut() {
            Some(last) if last.end >= range.start => last.end = last.end.max(range.end),
            _ => out.push(range),
        }
    }
    out
}

/// The sounds of one channel of a take over `part`: what went in, what came out and what the movement added.
fn players(take: &Take, channel: usize, part: &Range<usize>) -> Vec<Player> {
    let loud: Vec<f32> = take.residuals[channel][part.clone()]
        .iter()
        .map(|v| v * 10.0)
        .collect();
    let mut players = Vec::new();
    if let Some(input) = &take.input {
        players.push(Player::new("Source", &input[part.clone()]));
    }
    players.push(Player::new(
        "Output",
        &take.recording.channels[channel][part.clone()],
    ));
    players.push(Player::new("Residual", &loud).noted("+20 dB"));
    players
}

/// The plot of one failed knob check of a row. The lane shows what the check measures (click: the largest residual value;
/// zipper: the residual level over 20 ms; dropout: the output level against the quietest rest).
pub(crate) fn fault_plot(row: &Row, expected: &Expectation, take: &Take) -> Plot {
    let recording = &take.recording;
    let signal = &recording.channels[row.channel];
    let left = &take.residuals[row.channel];
    let motion = without(&recording.motion(row.kind), &recording.onsets);
    let rests = without(&recording.rests, &recording.onsets);
    let loudest = rests
        .iter()
        .map(|r| rms(&signal[r.clone()]))
        .fold(1e-9, f64::max);
    let db = |x: f64| (20.0 * (x / loudest).max(1e-6).log10()).clamp(-120.0, 40.0);
    let around = |bin: &Range<usize>| {
        let mid = (bin.start + bin.end) / 2;
        let half = WINDOW.max(bin.len()) / 2;
        mid.saturating_sub(half)..(mid + half).min(signal.len())
    };
    let dropout = expected.id == "dropout";
    let quietest = rests
        .iter()
        .flat_map(|r| {
            r.clone()
                .step_by(WINDOW)
                .filter(|&n| n + WINDOW <= r.end)
                .map(|n| rms(&signal[n..n + WINDOW]))
        })
        .fold(loudest, f64::min);
    let all = bins(signal.len());
    let levels: Vec<f64> = all
        .iter()
        .map(|bin| {
            round(match expected.id.as_str() {
                "click" => db(peak(&left[bin.clone()])),
                "dropout" => db(rms(&signal[around(bin)])) - db(quietest),
                _ => db(rms(&left[around(bin)])),
            })
        })
        .collect();
    let limit = expected.bound();
    let moving = |bin: &Range<usize>| {
        motion
            .iter()
            .any(|m| m.start <= bin.start && bin.end <= m.end)
    };
    let marks = joined(
        all.iter()
            .zip(&levels)
            .filter(|&(bin, &value)| moving(bin) && expected.over(value) > 0.0)
            .map(|(bin, _)| bin.clone()),
    );
    let badness = |value: f64| if dropout { -value } else { value };
    let worst = all
        .iter()
        .zip(&levels)
        .filter(|&(bin, _)| moving(bin))
        .max_by(|a, b| badness(*a.1).total_cmp(&badness(*b.1)))
        .map_or(0, |(bin, _)| (bin.start + bin.end) / 2);
    let part = excerpt(signal.len(), worst);
    let knob = all
        .iter()
        .map(|bin| {
            let block = (bin.start / 32).min(recording.positions.len().saturating_sub(1));
            round(recording.positions.get(block).copied().unwrap_or(0.0))
        })
        .collect();
    Plot {
        seconds: round(signal.len() as f64 / RATE),
        knob: Some(knob),
        output: envelope(signal),
        levels: Some(Levels {
            label: if dropout { "Level" } else { "Residual" }.into(),
            db: levels,
            limit_db: limit,
        }),
        marks: marks.iter().map(seconds).collect(),
        excerpt: seconds(&part),
        players: players(take, row.channel, &part),
    }
}

/// The plot of a failed module check: the sound and the place to look at.
pub(crate) fn sound_plot(evidence: &Evidence) -> Option<Plot> {
    let channel = evidence.channels.first()?;
    let at = evidence.at;
    let part = excerpt(channel.len(), at);
    Some(Plot {
        seconds: round(channel.len() as f64 / RATE),
        knob: None,
        output: envelope(channel),
        levels: None,
        marks: vec![seconds(
            &(at.saturating_sub(240)..(at + 240).min(channel.len())),
        )],
        excerpt: seconds(&part),
        players: vec![Player::new("Output", &channel[part.clone()])],
    })
}

#[cfg(test)]
mod tests;
