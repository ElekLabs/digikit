//! How a course is played on a panel knob: encoder events that follow the course as fast as a hand can.

use serde::Serialize;

use super::course::{BLOCK, Course};

/// Time between two events of a turning hand.
const STEP_MS: f64 = 8.0;
/// Encoder counts for one step of a knob of 0 to 127, over its range.
const RANGE_COUNTS: i32 = 508;
/// The most counts of one event: a flick goes over the range in 16 events.
const MOST: i32 = 32;
/// One knob step. Smaller differences are not turned.
const LEAST: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Turn {
    pub(crate) ms: f64,
    pub(crate) detents: i32,
}

/// The events of `course`, for a knob that starts at the first position. A knob that arrives at an end of its range is turned one
/// flick further, so that it reaches the stop although the firmware loses counts.
pub(crate) fn turns(course: &Course) -> Vec<Turn> {
    let ms_of_block = BLOCK as f64 / 48.0;
    let counts = |position: f64| (position * f64::from(RANGE_COUNTS)).round() as i32;
    let Some(&first) = course.positions.first() else {
        return Vec::new();
    };
    let (mut sent, mut at_stop) = (counts(first), true);
    let mut out = Vec::new();
    let mut ms = 0.0;
    while let Some(&position) = course.positions.get((ms / ms_of_block) as usize) {
        let wanted = counts(position) - sent;
        let detents = wanted.clamp(-MOST, MOST);
        let end = position == 0.0 || position == 1.0;
        if detents.abs() >= LEAST {
            out.push(Turn { ms, detents });
            sent += detents;
            at_stop = false;
        } else if end && !at_stop {
            let detents = if position == 0.0 { -MOST } else { MOST };
            out.push(Turn { ms, detents });
            at_stop = true;
        }
        ms += STEP_MS;
    }
    out
}

#[cfg(test)]
mod tests;
