//! How a course is sent as MIDI control changes: the value of the knob, at most once a millisecond (a control change takes that
//! long on the MIDI wire).

use super::course::{BLOCK, Course};

/// The value to send in each millisecond of `course`, `None` where it is the value sent last. The first millisecond sends the start.
pub(crate) fn values(course: &Course) -> Vec<Option<u8>> {
    let samples = course.positions.len() * BLOCK;
    let mut last = None;
    (0..samples / 48)
        .map(|ms| {
            let position = course.positions[ms * 48 / BLOCK];
            let value = (position * 127.0).round().clamp(0.0, 127.0) as u8;
            (last != Some(value)).then(|| {
                last = Some(value);
                value
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
