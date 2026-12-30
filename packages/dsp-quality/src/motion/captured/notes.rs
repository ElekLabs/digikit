//! The notes of a capture: where they start and are let go, and whether a note was lost. Silence that the knob makes is part of
//! its movement; a take that lost its note proves nothing.

use std::ops::Range;

use super::super::course::{BLOCK, Course};
use crate::measure::{db, rms, without};

/// A struck note is let go 50 ms before the next one.
const RELEASE: usize = 75 * BLOCK;
/// The start of a note, as the course leaves it out.
const ONSET: usize = 75 * BLOCK;
/// 10 ms: shorter than a note, longer than a cycle of the test sounds.
const WINDOW: usize = 480;
/// A window this far under the note's level holds no sound.
const SILENT_DB: f64 = -40.0;
/// Knob positions this close are the same one. A sample can end just short of the end of a knob, so this is narrow.
const SAME_POSITION: f64 = 0.02;

pub(super) struct Notes {
    /// The stretches that are the note's own start and release, not the knob's: they are not judged.
    pub(super) edges: Vec<Range<usize>>,
    /// The note stopped, and the knob does not explain it.
    pub(super) ended: bool,
}

impl Notes {
    /// `triggers` are the blocks in which a note starts, `positions` the knob in each block, `rests` where the knob rests.
    pub(super) fn of(
        channels: &[Vec<f32>],
        triggers: &[usize],
        struck: bool,
        positions: &[f64],
        rests: &[Range<usize>],
    ) -> Self {
        let samples = channels.iter().map(Vec::len).min().unwrap_or(0);
        let starts: Vec<usize> = triggers.iter().map(|&k| k * BLOCK).collect();
        let mut edges = Course::onsets(triggers);
        if struck {
            let ends = starts.iter().skip(1).copied().chain([samples]);
            edges.extend(ends.map(|end| end.saturating_sub(RELEASE)..end));
        }
        // the loudest 10 ms of a range
        let level = |range: Range<usize>| {
            range
                .step_by(WINDOW)
                .filter(|from| from + WINDOW <= samples)
                .flat_map(|from| channels.iter().map(move |c| rms(&c[from..from + WINDOW])))
                .fold(0.0, f64::max)
        };
        let silent = |range: Range<usize>, of_note: f64| db(level(range) / of_note) < SILENT_DB;
        let ended = if struck {
            // a struck note may be silent at one end of its knob: it is lost when it is silent at a rest, and sounds at another
            // rest with the knob at the same position
            let of_note = level(0..samples);
            let heard: Vec<(f64, bool)> = rests
                .iter()
                .filter_map(|rest| {
                    // only a note that starts in the rest has the knob's resting value from its start
                    let mut parts = without(std::slice::from_ref(rest), &edges);
                    parts.retain(|p| starts.iter().any(|s| (rest.start..=p.start).contains(s)));
                    let last = parts.last()?.end;
                    let sounds = parts.into_iter().any(|p| !silent(p, of_note));
                    Some((positions[(last - 1) / BLOCK], sounds))
                })
                .collect();
            heard.iter().any(|&(at, sounds)| {
                !sounds
                    && heard
                        .iter()
                        .any(|&(other, s)| s && (other - at).abs() <= SAME_POSITION)
            })
        } else {
            // a held note has its level from its start on, whatever the effects add later
            let start = starts.first().map_or(0, |&s| s + ONSET);
            let of_note = level(start..(start + WINDOW).min(samples));
            (start..samples)
                .step_by(WINDOW)
                .filter(|from| from + WINDOW <= samples)
                .any(|from| silent(from..from + WINDOW, of_note))
        };
        Self { edges, ended }
    }
}
