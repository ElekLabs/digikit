//! Whether a capture proves anything about a movement: the knob moved and the note sounded. Without that proof it is not judged.

/// The knob was read over at least this much of its range.
const REACH: f64 = 0.9;
/// The lowest and highest knob position read back; `None` when none was read.
pub(super) fn reached(positions: &[f64]) -> Option<(f64, f64)> {
    positions.iter().fold(None, |held, &p| {
        Some(held.map_or((p, p), |(lo, hi): (f64, f64)| (lo.min(p), hi.max(p))))
    })
}

/// Why a take proves nothing. `ended` says that the note stopped and the knob does not explain it.
pub(super) fn refusal(reached: Option<(f64, f64)>, ended: bool) -> Option<&'static str> {
    if !reached.is_some_and(|(lo, hi)| hi - lo >= REACH) {
        Some("knob not proved to move")
    } else {
        ended.then_some("the note ended")
    }
}
