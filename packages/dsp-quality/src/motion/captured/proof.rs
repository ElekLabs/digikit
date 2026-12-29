//! Whether a capture proves anything about a movement: the knob moved and the note sounded. Without that proof it is not judged.

/// The knob was read over at least this much of its range.
const REACH: f64 = 0.9;
/// A movement of which less than this share holds a sounding note says too little.
const HEARD: f64 = 0.5;

/// The lowest and highest knob position read back; `None` when none was read.
pub(super) fn reached(positions: &[f64]) -> Option<(f64, f64)> {
    positions.iter().fold(None, |held, &p| {
        Some(held.map_or((p, p), |(lo, hi): (f64, f64)| (lo.min(p), hi.max(p))))
    })
}

/// Why a row proves nothing. `ended` says that a held note stopped; `heard` is the share of the movement on a sounding note.
pub(super) fn refusal(
    reached: Option<(f64, f64)>,
    ended: bool,
    heard: f64,
) -> Option<&'static str> {
    if !reached.is_some_and(|(lo, hi)| hi - lo >= REACH) {
        Some("knob not proved to move")
    } else if ended {
        Some("the note ended")
    } else {
        (heard < HEARD).then_some("the note does not sound through the movement")
    }
}
