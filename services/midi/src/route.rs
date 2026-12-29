//! [`route`]: pure, a control change in, what to do out: the knob of the next live mapping of the message's channel and number, with the value scaled into the
//! mapping's range. It gives one at a time, so a change of the table between two calls into the firmware (they may block) is seen.
use crate::mappings::{Mappings, ANY_MACHINE};

/// One knob to set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Action {
    /// The firmware's code of the knob.
    pub code: u32,
    pub track: u32,
    /// The machine type the track must have (`ANY_MACHINE`: any).
    pub machine: u8,
    /// The value as the firmware takes it: the knob's value times 256.
    pub raw: i32,
}

/// The first slot from `from` on that the control change `message` (status byte, number, value) sets a knob with, and what it sets.
#[inline(never)]
pub fn route(mappings: &Mappings, from: usize, message: [u8; 3]) -> Option<(usize, Action)> {
    let [status, cc, value] = message;
    let mut next = from;
    let (slot, live) = loop {
        let slot = mappings.next_of(next, status & 0xf, cc)?;
        let live = mappings.live(slot);
        if live != 0 {
            break (slot, live);
        }
        next = slot + 1;
    };
    let m = mappings.record(slot);
    let action = Action {
        code: u32::from(live >> 7),
        track: u32::from(m.track),
        machine: live as u8 & ANY_MACHINE,
        raw: scale(m.from, m.to, value & 0x7f),
    };
    Some((slot, action))
}

/// CC value `v` (0..127) in `from ..= to`, to the nearest knob value, times 256.
#[inline]
pub fn scale(from: u8, to: u8, v: u8) -> i32 {
    let span = i32::from(to) - i32::from(from);
    let part = i32::from(v) * span;
    // the nearest, away from zero at a half: the same for a range and its inverse
    let part = (part + (part >> 31 | 1) * 63) / 127;
    (i32::from(from) + part) << 8
}

#[cfg(test)]
mod tests;
