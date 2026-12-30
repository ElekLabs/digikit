//! [`route`]: pure, a control change or note in, what to do out: the next live mapping of the message's channel and number, as a knob with the value scaled into the
//! mapping's range or as a press of an action. It gives one at a time, so a change of the table between two calls into the firmware (they may block) is seen.
use crate::mappings::{Mappings, ACTION, ANY_MACHINE, CC, NOTE};

/// One knob to set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Turn {
    /// The firmware's code of the knob.
    pub code: u32,
    pub track: u32,
    /// The machine type the track must have (`ANY_MACHINE`: any).
    pub machine: u8,
    /// The value as the firmware takes it: the knob's value times 256.
    pub raw: i32,
}

/// What one slot does with a message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Turn(Turn),
    /// A source of an action goes down or up (`Mappings::press`).
    Press {
        down: bool,
        note: bool,
    },
}

/// The first slot from `from` on that the message (status byte of a control change or a note, number, value) does something with, and what it does.
#[inline(never)]
pub fn route(mappings: &Mappings, from: usize, message: [u8; 3]) -> Option<(usize, Hit)> {
    let [status, number, value] = message;
    let value = value & 0x7f;
    let (kind, down) = match status >> 4 {
        0xb => (CC, value >= 64),
        0x9 => (NOTE, value != 0),
        0x8 => (NOTE, false),
        _ => return None,
    };
    let mut next = from;
    let (slot, live) = loop {
        let slot = mappings.next_of(next, kind << 4 | (status & 0xf), number)?;
        let live = mappings.live(slot);
        if live != 0 {
            break (slot, live);
        }
        next = slot + 1;
    };
    let m = mappings.record(slot);
    let hit = if m.target_kind() == ACTION {
        Hit::Press {
            down,
            note: kind == NOTE,
        }
    } else {
        Hit::Turn(Turn {
            code: u32::from(live >> 7),
            track: m.track(),
            machine: live as u8 & ANY_MACHINE,
            raw: scale(m.from, m.to, value),
        })
    };
    Some((slot, hit))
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
