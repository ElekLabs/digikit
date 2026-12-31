//! [`Sources`]: a MIDI message in; the control of a controller that it moves and its value out ([`Control`]). One reader for each kind of source: [`cc`], [`note`]
//! and [`nrpn`]. Everything after this file (the routes, LEARN, the presses of an action) sees a `Control` only. It belongs to the MIDI task.
mod cc;
mod note;
mod nrpn;

use nrpn::Data;
pub use nrpn::Nrpn;

/// The kind of a source, the high nibble of `Mapping::source`: an empty slot, a control change, an NRPN, a note.
pub const EMPTY: u8 = 0;
pub const CC: u8 = 1;
pub const NRPN: u8 = 2;
pub const NOTE: u8 = 3;

/// The value of a control.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Value {
    /// 7 bits, of a control change.
    Level(u8),
    /// 14 bits, of an NRPN: the data entry and its fine part.
    Fine(u16),
    /// A note goes down or up.
    Key(bool),
}

/// One control of a controller and what it says now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Control {
    /// `kind << 4 | channel`, as `Mapping::source`.
    pub source: u8,
    /// As `Mapping::number`.
    pub number: u16,
    pub value: Value,
}

/// Whether a mapping can have `number` as a source of the kind `kind`.
pub fn number_fits(kind: u8, number: u16) -> bool {
    match kind {
        CC => number <= 127 && !nrpn::is_selector(number as u8),
        NOTE => number <= 127,
        NRPN => nrpn::is_number(number),
        _ => false,
    }
}

/// What the MIDI task keeps of the messages before: the parameter number that is chosen on each channel.
#[derive(Default)]
pub struct Sources {
    nrpn: Nrpn,
}

impl Sources {
    pub const fn new() -> Sources {
        Sources { nrpn: Nrpn::new() }
    }

    /// `None` for a message that moves no control: it is no control change or note, it chooses a parameter number, or it is data that names no NRPN of ours.
    #[inline]
    pub fn read(&self, message: [u8; 3]) -> Option<Control> {
        let [status, first, second] = message;
        let (channel, first, second) = (status & 0xf, first & 0x7f, second & 0x7f);
        let (kind, (number, value)) = match status >> 4 {
            0x8 => (NOTE, note::read(false, first, second)),
            0x9 => (NOTE, note::read(true, first, second)),
            0xb => self.control_change(channel, first, second)?,
            _ => return None,
        };
        Some(Control {
            source: kind << 4 | channel,
            number,
            value,
        })
    }

    #[inline]
    fn control_change(&self, channel: u8, number: u8, value: u8) -> Option<(u8, (u16, Value))> {
        if nrpn::is_selector(number) {
            self.nrpn.select(channel, number, value);
            return None;
        }
        if nrpn::is_data(number) {
            match self.nrpn.data(channel, number, value) {
                Data::Nrpn(number, value) => return Some((NRPN, (number, value))),
                Data::Other => return None,
                Data::Control => {}
            }
        }
        self.nrpn.release(channel);
        Some((CC, cc::read(number, value)))
    }

    /// LEARN took `control`. Of an NRPN, the data that follows it belongs to it: the firmware does not get it ([`keeps`](Sources::keeps)).
    pub fn keep(&self, control: &Control) {
        if control.kind() == NRPN {
            self.nrpn.keep(control.source & 0xf);
        }
    }

    /// Whether `control` is data of an NRPN that [`keep`](Sources::keep) took, with no other control change of its channel since.
    pub fn keeps(&self, control: &Control) -> bool {
        control.kind() == NRPN && self.nrpn.keeps(control.source & 0xf)
    }
}

impl Control {
    pub fn kind(&self) -> u8 {
        self.source >> 4
    }

    /// Whether this is a note: its release belongs to its press.
    pub fn is_key(&self) -> bool {
        matches!(self.value, Value::Key(_))
    }

    /// Whether it is down, for an action: a note that is on, or a value in the upper half.
    pub fn down(&self) -> bool {
        match self.value {
            Value::Level(v) => v >= 64,
            Value::Fine(v) => v >= 64 << 7,
            Value::Key(down) => down,
        }
    }

    /// Whether LEARN can take it for a knob or, with `action`, for an action.
    pub fn learnable(&self, action: bool) -> bool {
        match self.value {
            Value::Level(_) => cc::is_learnable(self.number as u8),
            Value::Fine(_) => true,
            Value::Key(down) => action && down,
        }
    }
}

#[cfg(test)]
mod tests;
