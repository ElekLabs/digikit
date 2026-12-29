//! The rows of one capture: the course of the rig says where it rests and moves.

use std::{fs, ops::Range, path::Path};

use super::{
    super::{
        course::{Course, Motion},
        recording::Recording,
        row::Row,
        run::{Source, Take, rows},
    },
    capture::{Capture, channels},
    notes::Notes,
    proof::{reached, refusal},
};
use crate::measure::{db, rms, without};

pub(crate) struct Captured {
    pub(crate) capture: Capture,
    pub(crate) take: Take,
    pub(crate) rows: Vec<Row>,
    /// The knob positions read back, lowest and highest.
    pub(crate) reached: Option<(f64, f64)>,
    /// The share of each movement that is judged: the part on a sounding note.
    pub(crate) heard: [(Motion, f64); 3],
    /// The loudest resting signal, in dBFS: the level that the dB of the rows are relative to.
    pub(crate) signal_dbfs: f64,
}

impl Captured {
    pub(crate) fn read(manifest: &Path) -> Result<Self, String> {
        let text = fs::read(manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
        let capture: Capture =
            serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", manifest.display()))?;
        let dir = manifest.parent().unwrap_or(Path::new("."));
        let course = Course::continuous(true);
        let blocks = course.blocks();
        let positions = match capture.positions.len() {
            0 => course.positions,
            n if n == blocks => capture.positions.clone(),
            n => {
                return Err(format!(
                    "{}: {n} positions, {blocks} expected",
                    manifest.display()
                ));
            }
        };
        let moving = channels(dir, &capture.wav, blocks)?;
        // only what was recorded is judged
        let recorded = moving
            .iter()
            .map(Vec::len)
            .min()
            .ok_or_else(|| format!("{}: no channel", manifest.display()))?;
        let cut = |range: Range<usize>| range.start.min(recorded)..range.end.min(recorded);
        let notes = Notes::of(&moving, &capture.triggers, capture.struck);
        let mut recording = Recording {
            channels: moving,
            positions,
            rests: course.rest.into_iter().map(cut).collect(),
            motions: course
                .motions
                .into_iter()
                .map(|(kind, range)| (kind, cut(range)))
                .collect(),
            onsets: notes.edges,
        };
        let length = |ranges: Vec<Range<usize>>| ranges.iter().map(ExactSizeIterator::len).sum();
        let kinds = [Motion::Sweep, Motion::Jump, Motion::Wiggle];
        let whole: [usize; 3] = kinds.map(|kind| length(recording.motion(kind)));
        recording.onsets.extend(notes.silent);
        let heard = kinds.map(|kind| {
            let all = whole[kind as usize].max(1);
            (kind, length(recording.motion(kind)) as f64 / all as f64)
        });
        let take = Take {
            residuals: recording.residuals(),
            values: recording.positions.clone(),
            still: Vec::new(),
            recording,
        };
        let rests: Vec<Range<usize>> = without(&take.recording.rests, &take.recording.onsets);
        let loudest = take
            .recording
            .channels
            .iter()
            .flat_map(|c| rests.iter().map(|r| rms(&c[r.clone()])))
            .fold(0.0, f64::max);
        let source = Source {
            module: &format!("stock {} {}", capture.device, capture.how),
            stimulus: capture.stimulus.clone(),
            pitch: capture.pitch,
            struck: capture.struck,
        };
        let mut rows = rows(&take, &capture.device, &capture.knob, &source);
        let reached = reached(&capture.positions);
        for row in &mut rows {
            row.refused = refusal(reached, notes.ended, heard[row.kind as usize].1);
        }
        Ok(Self {
            reached,
            heard,
            signal_dbfs: db(loudest),
            capture,
            take,
            rows,
        })
    }
}
