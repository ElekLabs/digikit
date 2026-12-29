//! The notes of a capture: which stretches hold a sounding note, so that a movement is judged on a note and not on its start, its
//! release, its end or silence.

use std::ops::Range;

use super::super::course::{BLOCK, Course};
use crate::measure::{db, rms};

/// A struck note is let go 50 ms before the next one.
const RELEASE: usize = 75 * BLOCK;
/// The start of a note, as the course leaves it out.
const ONSET: usize = 75 * BLOCK;
/// 10 ms: shorter than a note, longer than a cycle of the test sounds.
const WINDOW: usize = 480;
/// A window this far under the note's level holds no sound.
const SILENT_DB: f64 = -40.0;

pub(super) struct Notes {
    /// The starts, releases and first milliseconds of the notes.
    pub(super) edges: Vec<Range<usize>>,
    /// Whole intervals between two struck notes in which the note does not sound through.
    pub(super) silent: Vec<Range<usize>>,
    /// A held note stopped sounding.
    pub(super) ended: bool,
}

impl Notes {
    /// `triggers` are the blocks in which a note starts.
    pub(super) fn of(channels: &[Vec<f32>], triggers: &[usize], struck: bool) -> Self {
        let samples = channels.iter().map(Vec::len).min().unwrap_or(0);
        let starts: Vec<usize> = triggers.iter().map(|&k| k * BLOCK).collect();
        let ends: Vec<usize> = starts.iter().skip(1).copied().chain([samples]).collect();
        let mut edges = Course::onsets(triggers);
        if struck {
            edges.extend(ends.iter().map(|&end| end.saturating_sub(RELEASE)..end));
        }
        let level = |from: usize, to: usize| {
            channels
                .iter()
                .map(|channel| rms(&channel[from..to]))
                .fold(0.0, f64::max)
        };
        let windows = |range: Range<usize>| {
            range
                .step_by(WINDOW)
                .map(move |from| (from, from + WINDOW))
                .filter(move |&(_, to)| to <= samples)
        };
        // a held note has its level from its start on, whatever the effects add later; a struck one may start silent at this end
        // of its knob, so the take's loudest window gives the level
        let level_of_note = if struck {
            windows(0..samples)
                .map(|(from, to)| level(from, to))
                .fold(0.0, f64::max)
        } else {
            starts.first().map_or(0.0, |&start| {
                let from = (start + ONSET).min(samples.saturating_sub(WINDOW));
                level(from, (from + WINDOW).min(samples))
            })
        };
        let sounds_through = |start: usize, end: usize| {
            let held = start + ONSET..if struck {
                end.saturating_sub(RELEASE)
            } else {
                end
            };
            windows(held).all(|(from, to)| db(level(from, to) / level_of_note) >= SILENT_DB)
        };
        let silent: Vec<Range<usize>> = starts
            .iter()
            .zip(&ends)
            .filter(|&(&start, &end)| !sounds_through(start, end))
            .map(|(&start, &end)| start..end)
            .collect();
        let ended = !struck && !silent.is_empty();
        Self {
            edges,
            silent: if struck { silent } else { Vec::new() },
            ended,
        }
    }
}
