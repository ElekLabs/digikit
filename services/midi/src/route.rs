//! [`route`]: pure, a control change and one slot in, what to do out: the knob of a live mapping of the message's channel and number, with the value scaled into the
//! mapping's range. It reads one slot at a time, so a change of the table between two calls into the firmware (they may block) is seen.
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

/// What `slot` does for the control change `message` (status byte, number, value).
#[inline]
pub fn route(mappings: &Mappings, slot: usize, message: [u8; 3]) -> Option<Action> {
    let live = mappings.live(slot);
    if live == 0 {
        return None;
    }
    let [status, cc, value] = message;
    let m = mappings.record(slot);
    if m.channel != status & 0xf || m.cc != cc {
        return None;
    }
    Some(Action {
        code: u32::from(live >> 7),
        track: u32::from(m.track),
        machine: live as u8 & ANY_MACHINE,
        raw: scale(m.from, m.to, value & 0x7f),
    })
}

/// CC value `v` (0..127) in `from ..= to`, to the nearest knob value, times 256.
#[inline]
pub fn scale(from: u8, to: u8, v: u8) -> i32 {
    let span = i32::from(to) - i32::from(from);
    let part = i32::from(v) * span;
    // the nearest, away from zero at a half: the same for a range and its inverse
    let part = (part + if part < 0 { -63 } else { 63 }) / 127;
    (i32::from(from) + part) << 8
}

#[cfg(test)]
mod tests;
