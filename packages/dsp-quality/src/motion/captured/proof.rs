//! Whether a capture proves anything: the knob moved, and a held note still sounded. A take without that proof is not judged.

use crate::measure::{db, rms};

use super::super::recording::Recording;

/// The knob was read over at least this much of its range.
const REACH: f64 = 0.9;
/// A change against the still take from this level on shows that the knob moved, where its value cannot be read.
const CLEAR_CHANGE_DB: f64 = -40.0;
/// A held note that rests this far under its loudest rest has ended.
const ENDED_DB: f64 = -40.0;

/// The lowest and highest knob position read back; `None` when none was read.
pub(super) fn reached(positions: &[f64]) -> Option<(f64, f64)> {
    positions.iter().fold(None, |held, &p| {
        Some(held.map_or((p, p), |(lo, hi): (f64, f64)| (lo.min(p), hi.max(p))))
    })
}

/// Why the take proves nothing. `change_db` is the change of the whole take against the still one, when there is one.
pub(super) fn refusal(
    reached: Option<(f64, f64)>,
    change_db: Option<f64>,
    struck: bool,
    recording: &Recording,
) -> Option<&'static str> {
    let read = reached.is_some_and(|(lo, hi)| hi - lo >= REACH);
    if !read && !change_db.is_some_and(|db| db >= CLEAR_CHANGE_DB) {
        return Some("knob not proved to move");
    }
    (!struck && ended(recording)).then_some("the note ended")
}

fn ended(recording: &Recording) -> bool {
    let levels: Vec<f64> = recording
        .rests
        .iter()
        .flat_map(|rest| crate::measure::without(std::slice::from_ref(rest), &recording.onsets))
        .map(|part| {
            recording
                .channels
                .iter()
                .map(|channel| rms(&channel[part.clone()]))
                .fold(0.0, f64::max)
        })
        .collect();
    let loudest = levels.iter().copied().fold(0.0, f64::max);
    levels.iter().any(|&level| db(level / loudest) < ENDED_DB)
}
