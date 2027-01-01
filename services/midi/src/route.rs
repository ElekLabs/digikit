//! [`route`]: pure, a [`Control`] in, what to do out: the next live mapping of the control, as a knob with the value scaled into the
//! mapping's range or as a press of an action. It gives one at a time, so a change of the table between two calls into the firmware (they may block) is seen.
use crate::mappings::{Mappings, ACTION, ANY_MACHINE};
use crate::source::{Control, Value};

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
    /// A setting of a module (no firmware row): the UI task sets it.
    Value(i32),
    /// A source of an action goes down or up (`Mappings::press`).
    Press {
        down: bool,
        note: bool,
    },
}

/// The first slot from `from` on that the control does something with, and what it does.
#[inline(never)]
pub fn route(mappings: &Mappings, from: usize, control: &Control) -> Option<(usize, Hit)> {
    let mut next = from;
    let (slot, live) = loop {
        let slot = mappings.next_of(next, control.source, control.number)?;
        let live = mappings.live(slot);
        if live != 0 {
            break (slot, live);
        }
        next = slot + 1;
    };
    let m = mappings.record(slot);
    // the word of a setting of a module has no code: no code is 0
    let code = u32::from(live >> 7);
    let turn = |raw| {
        if code == 0 {
            return Hit::Value(raw);
        }
        Hit::Turn(Turn {
            code,
            track: m.track(),
            machine: live as u8 & ANY_MACHINE,
            raw,
        })
    };
    let hit = match control.value {
        _ if m.target_kind() == ACTION => Hit::Press {
            down: control.down(),
            note: control.is_key(),
        },
        Value::Level(v) => turn(scale(m.from, m.to, v)),
        Value::Fine(v) => turn(scale_fine(m.from, m.to, v)),
        // a note sets no knob (`Mapping::kinds_fit`)
        Value::Key(_) => return None,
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

/// NRPN value `v` (14 bits) in `from ..= to`, times 256. As the firmware takes an NRPN: with the full range the data is the knob's value and the fine data is its
/// fraction. Above the end of the range it stays at the end.
#[inline]
pub fn scale_fine(from: u8, to: u8, v: u16) -> i32 {
    let span = i32::from(to) - i32::from(from);
    let v = i32::from(v).min(127 << 7);
    (i32::from(from) << 8) + span * v * 2 / 127
}

#[cfg(test)]
mod tests;
